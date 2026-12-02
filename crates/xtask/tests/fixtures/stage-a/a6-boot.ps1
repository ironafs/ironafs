# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
param(
    [Parameter(Mandatory)][string]$RunDirectory,
    [Parameter(Mandatory)][string]$PreparedBase,
    [Parameter(Mandatory)][string]$RuntimeRoot,
    [Parameter(Mandatory)][string]$RuntimeManifest,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{64}$')][string]$InputDigest
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
foreach ($pathValue in @($RunDirectory, $PreparedBase, $RuntimeRoot)) {
    if ($pathValue -notmatch '^[A-Za-z]:[\\/][A-Za-z0-9_.\\/-]+$' -or $pathValue -match '(^|[\\/])\.\.([\\/]|$)') {
        throw 'A6 paths must name the task-owned disk without QEMU argument separators'
    }
}
$root = (Get-Item -LiteralPath $RunDirectory).FullName
$runtime = (Get-Item -LiteralPath $RuntimeRoot).FullName
$base = Get-Item -LiteralPath $PreparedBase
$qualifiedRuntime = '3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e'
$Mode = 'measurement'
$emu = "$runtime/bin/qemu-system-x86_64.exe"
$env:Path = "$env:SystemRoot\System32;$env:SystemRoot"
if (Get-Process -Name 'qemu-system-*' -ErrorAction SilentlyContinue) { throw 'Another QEMU instance is active' }
$receipt = "$root\$Mode-host-receipt.txt"
if (Test-Path -LiteralPath $receipt) { throw 'Boot receipt already exists' }
$record = "$root\$Mode-evidence.raw"
$blob = "$root\$Mode-evidence-65536.bin"
$disk = "$root\$Mode-boot.raw"
$inputMedia = "$root\input.iso"
$qmpLog = "$root\$Mode-qmp.jsonl"
$verifiedFiles = [Collections.Generic.List[IO.FileStream]]::new()
function Add-Receipt([string]$Line) {
    Add-Content -LiteralPath $receipt -Value $Line -Encoding ASCII
}
function Disk-Backend([string]$Node, [string]$Path, [string]$ReadOnly) {
    $unixPath = $Path.Replace('\', '/')
    "driver=file,node-name=$Node-file,filename=$unixPath,read-only=$ReadOnly"
    "driver=raw,node-name=$Node,file=$Node-file,read-only=$ReadOnly"
}
function Lock-VerifiedFile([string]$Path, [string]$Digest) {
    $handle = [IO.File]::Open($Path, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::Read)
    $verifiedFiles.Add($handle)
    if ((Get-FileHash -InputStream $handle).Hash -ne $Digest) { throw 'A6 file digest mismatch' }
}
function Confirm-Runtime {
    $directory = Get-Item -LiteralPath $runtime -Force
    for ($ancestor = $directory; $ancestor; $ancestor = $ancestor.Parent) {
        if (!$ancestor.PSIsContainer -or ($ancestor.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
            throw 'A6 runtime root must be a regular directory on a local drive'
        }
    }
    $manifest = Get-Item -LiteralPath $RuntimeManifest -Force
    if ($manifest.PSIsContainer -or $manifest.Length -ne 22289 -or
        ($manifest.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw 'Unexpected runtime manifest' }
    Lock-VerifiedFile $manifest.FullName $qualifiedRuntime
    $entries = @{}
    $directories = @{}
    foreach ($line in [IO.File]::ReadAllLines($manifest.FullName, [Text.Encoding]::ASCII)) {
        if ($line -cnotmatch '\A([0-9a-f]{64})  ucrt64/([A-Za-z0-9_.+,-]+(?:/[A-Za-z0-9_.+,-]+)*)\z') {
            throw 'Invalid runtime manifest line'
        }
        $relative = $Matches[2]
        $hash = $Matches[1]
        if ($relative -match '(^|/)\.{1,2}(/|$)|\.(/|$)' -or $entries.ContainsKey($relative)) {
            throw 'Ambiguous runtime manifest path'
        }
        $entries[$relative] = $hash
        for ($split = $relative.LastIndexOf('/'); $split -ge 0; $split = $relative.LastIndexOf('/')) {
            $relative = $relative.Substring(0, $split)
            $directories[$relative] = $true
        }
    }
    if ($entries.Count -ne 230) { throw 'Incomplete runtime manifest' }
    $pending = [Collections.Generic.Stack[IO.DirectoryInfo]]::new()
    $pending.Push($directory)
    $prefix = $directory.FullName.TrimEnd('\', '/').Length + 1
    while ($pending.Count) {
        $parent = $pending.Pop()
        foreach ($item in Get-ChildItem -LiteralPath $parent.FullName -Force) {
            $relative = $item.FullName.Substring($prefix).Replace('\', '/')
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Reparse point in A6 runtime' }
            if ($item.PSIsContainer) {
                if (!$directories.ContainsKey($relative)) { throw 'Unexpected A6 runtime directory' }
                $pending.Push($item)
            } else {
                if (!$entries.ContainsKey($relative)) { throw 'Unexpected A6 runtime file' }
                Lock-VerifiedFile $item.FullName $entries[$relative]
                $entries.Remove($relative)
            }
        }
    }
    if ($entries.Count) { throw 'The A6 runtime is missing qualified files' }
}
function Read-Qmp([System.IO.StreamReader]$Reader, [int]$Milliseconds) {
    $pending = $Reader.ReadLineAsync()
    if (!$pending.Wait($Milliseconds)) { throw 'QMP response timed out' }
    $pending.Result
}
function Ask-Qmp([string]$Command, [hashtable]$Parameters) {
    $request = @{execute=$Command}
    if ($Parameters) { $request.arguments = $Parameters }
    $writer.WriteLine(($request | ConvertTo-Json -Compress -Depth 8))
    do {
        $line = Read-Qmp $reader 45000
        if (!$line) { throw 'QMP disconnected' }
        Add-Content -LiteralPath $qmpLog -Value $line -Encoding ASCII
        $reply = $line | ConvertFrom-Json
    } while ($reply.event)
    if (!$reply.PSObject.Properties['return']) { throw "QMP $Command failed: $line" }
    $reply.return
}
function Confirm-GuestHardware {
    $blocks = @(Ask-Qmp 'query-block')
    $expectedBlocks = @{
        a6boot = @{ Device='bootdisk'; ReadOnly=$false; Path=$disk }
        a6input = @{ Device='inputdisk'; ReadOnly=$true; Path=$inputMedia }
        a6evidence = @{ Device='evidencedisk'; ReadOnly=$false; Path=$record }
    }
    if ($blocks.Count -ne $expectedBlocks.Count) { throw 'Unexpected QMP block inventory' }
    foreach ($block in $blocks) {
        $inserted = $block.inserted
        $node = $inserted.'node-name'
        $expected = $expectedBlocks[$node]
        if (!$expected -or $block.qdev -cne "/machine/peripheral/$($expected.Device)/virtio-backend" -or
            $inserted.drv -cne 'raw' -or $inserted.ro -isnot [bool] -or $inserted.ro -ne $expected.ReadOnly -or
            $inserted.file -cne $expected.Path.Replace('\', '/') -or $inserted.backing_file_depth -ne 0 -or
            @($inserted.children).Count -ne 1 -or $inserted.children[0].'node-name' -cne "${node}-file" -or
            $inserted.children[0].child -cne 'file') {
            throw 'Unexpected QMP block device'
        }
        $expectedBlocks.Remove($node)
    }
    $pci = @(Ask-Qmp 'query-pci')
    $expectedPci = @{
        0 = '32902:10688:6900:4352:1536:'
        4 = '6900:4097:6900:2:256:bootdisk'
        5 = '6900:4097:6900:2:256:inputdisk'
        6 = '6900:4097:6900:2:256:evidencedisk'
        31 = '32902:10520:6900:4352:1537:'
    }
    if ($pci.Count -ne 1 -or $pci[0].bus -ne 0 -or @($pci[0].devices).Count -ne $expectedPci.Count) {
        throw 'Unexpected QMP PCI inventory'
    }
    foreach ($device in $pci[0].devices) {
        $identity = '{0}:{1}:{2}:{3}:{4}:{5}' -f $device.id.vendor, $device.id.device,
            $device.id.'subsystem-vendor', $device.id.subsystem, $device.class_info.class, $device.qdev_id
        if ($device.bus -ne 0 -or $device.function -ne 0 -or $device.PSObject.Properties['pci_bridge'] -or
            !$expectedPci.ContainsKey([int]$device.slot) -or $identity -cne $expectedPci[[int]$device.slot]) {
            throw 'Unexpected QMP PCI device'
        }
        $expectedPci.Remove([int]$device.slot)
    }
    $chardev = @(Ask-Qmp 'query-chardev')
    if ($chardev.Count -ne 1 -or $chardev[0].label -cne 'compat_monitor0' -or $chardev[0].filename -notlike 'tcp:127.0.0.1:*') {
        throw 'Unexpected character device'
    }
    $cpus = @(Ask-Qmp 'query-hotpluggable-cpus')
    if ($cpus.Count -ne 4 -or @($cpus | Where-Object {
        $_.'qom-path' -and $_.type -ceq 'max-x86_64-cpu' -and $_.'vcpus-count' -eq 1
    }).Count -ne 4) { throw 'Unexpected CPU slots' }
    $tree = Ask-Qmp 'human-monitor-command' @{'command-line'='info qtree'}
    $nodes = [regex]::Matches($tree, '(?m)^ *(?:dev: |bus: |addr = |drive = |serial = |x-smi-cpu-hot(?:un)?plug = )[^\r\n]*') |
        ForEach-Object { $_.Value }
    $expectedTree = @(
        'bus: main-system-bus',
        '  dev: hpet, id ""',
        '  dev: ioapic, id ""',
        '  dev: q35-pcihost, id ""',
        '    bus: pcie.0',
        '      dev: virtio-blk-pci, id "evidencedisk"',
        '        addr = 06.0',
        '        bus: virtio-bus',
        '          dev: virtio-blk-device, id ""',
        '            drive = "a6evidence"',
        '            serial = "a6-evidence"',
        '      dev: virtio-blk-pci, id "inputdisk"',
        '        addr = 05.0',
        '        bus: virtio-bus',
        '          dev: virtio-blk-device, id ""',
        '            drive = "a6input"',
        '            serial = "a6-input"',
        '      dev: virtio-blk-pci, id "bootdisk"',
        '        addr = 04.0',
        '        bus: virtio-bus',
        '          dev: virtio-blk-device, id ""',
        '            drive = "a6boot"',
        '            serial = "a6-boot"',
        '      dev: ICH9-LPC, id ""',
        '        x-smi-cpu-hotplug = false',
        '        x-smi-cpu-hotunplug = false',
        '        addr = 1f.0',
        '        bus: isa.0',
        '          dev: isa-pcspk, id ""',
        '          dev: isa-pit, id ""',
        '          dev: isa-i8259, id ""',
        '          dev: isa-i8259, id ""',
        '          dev: mc146818rtc, id ""',
        '          dev: i8257, id ""',
        '          dev: i8257, id ""',
        '      dev: mch, id ""',
        '        addr = 00.0',
        '  dev: fw_cfg_io, id ""',
        '  dev: kvmvapic, id ""'
    )
    if (($nodes -join "`n") -cne ($expectedTree -join "`n")) { throw 'Unexpected guest-device tree' }
    $network = Ask-Qmp 'human-monitor-command' @{'command-line'='info network'}
    if (![string]::IsNullOrWhiteSpace($network)) { throw 'Unexpected network backend' }
}

try {
    Add-Receipt "mode=$Mode"
    if (Test-Path -LiteralPath $qmpLog) { throw 'QMP trace already exists' }
    Confirm-Runtime
    Add-Receipt "runtime_sha256=$qualifiedRuntime"
    Lock-VerifiedFile $inputMedia $InputDigest
    Add-Receipt "input_sha256=$InputDigest"
    if (Test-Path -LiteralPath $disk) { throw 'Measurement disk already exists' }
    if (!$base.IsReadOnly) { throw 'Qualified base must be read-only' }
    $baseHash = (Get-FileHash -LiteralPath $base.FullName).Hash
    if ($baseHash -ne '4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048') {
        throw 'Qualified base digest mismatch'
    }
    Copy-Item -LiteralPath $base.FullName -Destination $disk
    (Get-Item -LiteralPath $disk).IsReadOnly = $false
    if ((Get-FileHash -LiteralPath $disk).Hash -ne $baseHash) { throw 'Copied boot disk digest mismatch' }
    Add-Receipt "prepared_base_sha256=$baseHash"

    $blank = [IO.File]::Open($record, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write, [IO.FileShare]::None)
    try { $blank.SetLength(1048576) } finally { $blank.Dispose() }

    $listener = [Net.Sockets.TcpListener]::new([Net.IPAddress]::Loopback, 0)
    $listener.Start()
    $port = $listener.LocalEndpoint.Port
    $listener.Stop()
    $boot, $bootFormat = Disk-Backend 'a6boot' $disk 'off'
    $feed, $feedFormat = Disk-Backend 'a6input' $inputMedia 'on'
    $out, $outFormat = Disk-Backend 'a6evidence' $record 'off'
    $arguments = @(
        '-no-user-config', '-nodefaults', '-S',
        '-machine', 'pc-q35-11.1,accel=tcg,usb=off,sata=off,smbus=off,vmport=off,smm=off,i8042=off',
        '-global', 'ICH9-LPC.acpi-pci-hotplug-with-bridge-support=off',
        '-global', 'ICH9-LPC.x-smi-cpu-hotplug=off',
        '-global', 'ICH9-LPC.x-smi-cpu-hotunplug=off',
        '-cpu', 'max', '-smp', '4,maxcpus=4', '-m', '4096',
        '-display', 'none', '-serial', 'none', '-parallel', 'none', '-monitor', 'none',
        '-nic', 'none', '-no-reboot', '-boot', 'strict=on',
        '-L', "$runtime/share/qemu", '-bios', "$runtime/share/qemu/bios-256k.bin",
        '-qmp', ('tcp:127.0.0.1:{0},server=on,wait=off' -f $port),
        '-blockdev', $boot, '-blockdev', $bootFormat,
        '-blockdev', $feed, '-blockdev', $feedFormat,
        '-blockdev', $out, '-blockdev', $outFormat,
        '-device', 'virtio-blk-pci,id=bootdisk,bus=pcie.0,addr=0x04,drive=a6boot,serial=a6-boot,bootindex=0',
        '-device', 'virtio-blk-pci,id=inputdisk,bus=pcie.0,addr=0x05,drive=a6input,serial=a6-input',
        '-device', 'virtio-blk-pci,id=evidencedisk,bus=pcie.0,addr=0x06,drive=a6evidence,serial=a6-evidence'
    )
    $arguments | Set-Content -LiteralPath "$root\$Mode-definition.txt" -Encoding ASCII
    Add-Receipt ('definition_sha256=' + (Get-FileHash -LiteralPath "$root\$Mode-definition.txt").Hash)
    Add-Receipt ('start_utc=' + [DateTime]::UtcNow.ToString('o'))
    $process = Start-Process -FilePath $emu -ArgumentList $arguments -WorkingDirectory "$runtime/bin" -PassThru -RedirectStandardOutput "$root\$Mode-hypervisor.out" -RedirectStandardError "$root\$Mode-hypervisor.err"
    $null = $process.Handle
    Add-Receipt ('pid=' + $process.Id)
    $client = [Net.Sockets.TcpClient]::new()
    try {
        $listenDeadline = [DateTime]::UtcNow.AddSeconds(20)
        do {
            if ($process.HasExited) { throw 'QEMU exited before monitor became available' }
            $bind = Get-NetTCPConnection -OwningProcess $process.Id -State Listen -ErrorAction SilentlyContinue |
                Where-Object { $_.LocalAddress -eq '127.0.0.1' -and $_.LocalPort -eq $port }
            if (!$bind) { Start-Sleep -Milliseconds 200 }
        } until ($bind -or [DateTime]::UtcNow -ge $listenDeadline)
        if (!$bind) { throw 'QEMU did not bind the private loopback monitor' }
        $client.Connect([Net.IPAddress]::Loopback, $port)
        $stream = $client.GetStream()
        $reader = New-Object IO.StreamReader($stream)
        $writer = New-Object IO.StreamWriter($stream)
        $writer.AutoFlush = $true
        $hello = Read-Qmp $reader 7000
        Add-Content -LiteralPath $qmpLog -Value $hello -Encoding ASCII
        $version = ($hello | ConvertFrom-Json).QMP.version.qemu
        if ("$($version.major).$($version.minor).$($version.micro)" -ne '11.1.3') { throw 'Unexpected QEMU version' }
        $null = Ask-Qmp 'qmp_capabilities'
        $status = Ask-Qmp 'query-status'
        if ($status.status -cne 'prelaunch' -or $status.running -isnot [bool] -or $status.running) {
            throw 'VM was not paused for inventory'
        }
        Confirm-GuestHardware
        $null = Ask-Qmp 'cont'
        $limit = 5700000
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $shutdown = $false
        while ($true) {
            $remaining = $limit - $timer.ElapsedMilliseconds
            if ($remaining -le 0) { break }
            $line = Read-Qmp $reader ([int]$remaining)
            if (!$line) { break }
            Add-Content -LiteralPath $qmpLog -Value $line -Encoding ASCII
            $event = $line | ConvertFrom-Json
            if ($event.event -eq 'SHUTDOWN' -and $event.data.guest -and $event.data.reason -eq 'guest-shutdown') {
                $shutdown = $true
                break
            }
        }
        if (!$shutdown -or !$process.WaitForExit(20000)) { throw 'No verified guest shutdown' }
    } finally {
        $client.Dispose()
        if (!$process.HasExited) { Stop-Process -Id $process.Id }
    }
    Add-Receipt ('stop_utc=' + [DateTime]::UtcNow.ToString('o'))
    if ($process.ExitCode -ne 0) { throw ('QEMU exit=' + $process.ExitCode) }
    foreach ($handle in $verifiedFiles) { $handle.Dispose() }
    $verifiedFiles.Clear()
    Add-Receipt ('qmp_sha256=' + (Get-FileHash -LiteralPath $qmpLog).Hash)
    foreach ($closedPath in @($disk,$inputMedia,$record)) {
        $handle = [IO.File]::Open($closedPath, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
        $handle.Dispose()
    }
    Add-Receipt 'backing_handles_released=true'
    $bytes = New-Object byte[] 65536
    $handle = [IO.File]::Open($record, [IO.FileMode]::Open, [IO.FileAccess]::Read, [IO.FileShare]::None)
    try {
        $offset = 0
        while ($offset -lt $bytes.Length) {
            $got = $handle.Read($bytes, $offset, $bytes.Length - $offset)
            if (!$got) { throw 'Evidence device ended early' }
            $offset += $got
        }
    } finally { $handle.Dispose() }
    [IO.File]::WriteAllBytes($blob, $bytes)
    Add-Receipt 'copy_offset=0'
    Add-Receipt 'copy_bytes=65536'
    Add-Receipt ('copy_sha256=' + (Get-FileHash -LiteralPath $blob).Hash)
    Add-Receipt 'result=copied'
} catch {
    Add-Receipt ('error=' + $_.Exception.Message)
    throw
} finally {
    foreach ($handle in $verifiedFiles) { $handle.Dispose() }
}
