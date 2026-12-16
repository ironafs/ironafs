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
function Get-LocalItem([string]$Path, [switch]$Directory) {
    $normalized = $Path.Replace('/', '\')
    if ($Directory) { $normalized = $normalized.TrimEnd([char]'\') }
    if ($normalized -cnotmatch '\A[A-Za-z]:\\[A-Za-z0-9_.-]+(?:\\[A-Za-z0-9_.-]+)*\z') {
        throw 'A6 paths must name the task-owned disk without QEMU argument separators'
    }
    $parts = $normalized.Substring(3).Split([char]'\')
    foreach ($part in $parts) {
        if ($part.EndsWith('.') -or $part -match '\A(?:CON|PRN|AUX|NUL|COM[0-9]|LPT[0-9])(?:\.|\z)') {
            throw 'Ambiguous A6 path component'
        }
    }
    $current = $normalized.Substring(0, 3)
    if ([IO.DriveInfo]::new($current).DriveType -ne [IO.DriveType]::Fixed) { throw 'A6 requires a local fixed drive' }
    for ($index = 0; $index -le $parts.Count; $index++) {
        $attributes = [IO.File]::GetAttributes($current)
        $isDirectory = [bool]($attributes -band [IO.FileAttributes]::Directory)
        if (($attributes -band [IO.FileAttributes]::ReparsePoint) -or
            $isDirectory -ne ($index -lt $parts.Count -or $Directory)) {
            throw 'Unexpected path type or reparse point in A6 path'
        }
        if ($index -lt $parts.Count) { $current = [IO.Path]::Combine($current, $parts[$index]) }
    }
    if ($Directory) { [IO.DirectoryInfo]::new($current) } else { [IO.FileInfo]::new($current) }
}
function Confirm-NewFile([string]$Path) {
    try { $null = [IO.File]::GetAttributes($Path) } catch [IO.FileNotFoundException] { return }
    throw 'A6 output path already exists'
}

$root = (Get-LocalItem $RunDirectory -Directory).FullName
$runtimeDirectory = Get-LocalItem $RuntimeRoot -Directory
$runtime = $runtimeDirectory.FullName
$base = Get-LocalItem $PreparedBase
$manifest = Get-LocalItem $RuntimeManifest
$qualifiedRuntime = '3abd9ba331e9c7413e1d09a4356491b86f9ff30010ad49cab5eb206e3a2ca30e'
$Mode = 'measurement'
$emu = "$runtime/bin/qemu-system-x86_64.exe"
if (Get-Process -Name 'qemu-system-*' -ErrorAction SilentlyContinue) { throw 'Another QEMU instance is active' }
$receipt = "$root\$Mode-host-receipt.txt"
$record = "$root\$Mode-evidence.raw"
$blob = "$root\$Mode-evidence-65536.bin"
$disk = "$root\$Mode-boot.raw"
$inputMedia = (Get-LocalItem "$root\input.iso").FullName
$qmpLog = "$root\$Mode-qmp.jsonl"
$definition = "$root\$Mode-definition.txt"
$stdoutPath = "$root\$Mode-hypervisor.out"
$stderrPath = "$root\$Mode-hypervisor.err"
foreach ($outputPath in @($receipt, $record, $blob, $disk, $qmpLog, $definition, $stdoutPath, $stderrPath)) {
    Confirm-NewFile $outputPath
}
$verifiedFiles = [Collections.Generic.List[IO.FileStream]]::new()
function Append-Line([string]$Path, [string]$Line) {
    [IO.File]::AppendAllText($Path, $Line + [Environment]::NewLine, [Text.Encoding]::ASCII)
}
function Add-Receipt([string]$Line) {
    Append-Line $receipt $Line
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
function Get-FileDigest([string]$Path) {
    $handle = [IO.File]::OpenRead($Path)
    try { (Get-FileHash -InputStream $handle).Hash } finally { $handle.Dispose() }
}
function Confirm-Runtime {
    $handle = [IO.File]::OpenRead($manifest.FullName)
    $verifiedFiles.Add($handle)
    if ($handle.Length -ne 22289) { throw 'Unexpected runtime manifest length' }
    $bytes = New-Object byte[] 22289
    $offset = 0
    while ($offset -lt $bytes.Length) {
        $got = $handle.Read($bytes, $offset, $bytes.Length - $offset)
        if (!$got) { throw 'Runtime manifest ended early' }
        $offset += $got
    }
    $sha256 = [Security.Cryptography.SHA256]::Create()
    try {
        $hash = [BitConverter]::ToString($sha256.ComputeHash($bytes)).Replace('-', '')
    } finally { $sha256.Dispose() }
    if ($hash -ne $qualifiedRuntime -or $bytes[-1] -ne 10) { throw 'A6 runtime manifest digest mismatch' }
    $entries = @{}
    $directories = @{}
    $lines = [Text.Encoding]::ASCII.GetString($bytes, 0, $bytes.Length - 1).Split([char]10)
    foreach ($line in $lines) {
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
    $pending.Push($runtimeDirectory)
    $prefix = $runtime.Length + 1
    while ($pending.Count) {
        $parent = $pending.Pop()
        foreach ($item in $parent.EnumerateFileSystemInfos()) {
            $relative = $item.FullName.Substring($prefix).Replace('\', '/')
            if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw 'Reparse point in A6 runtime' }
            if ($item -is [IO.DirectoryInfo]) {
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
        Append-Line $qmpLog $line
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

$process = $null
$started = $false
$stdoutFile = $null
$stderrFile = $null
$stdoutPipe = $null
$stderrPipe = $null
[Threading.Tasks.Task[]]$logCopies = @()
$logDrainAttempted = $false
try {
    Add-Receipt "mode=$Mode"
    Confirm-Runtime
    Add-Receipt "runtime_sha256=$qualifiedRuntime"
    Lock-VerifiedFile $inputMedia $InputDigest
    Add-Receipt "input_sha256=$InputDigest"
    if (!$base.IsReadOnly) { throw 'Qualified base must be read-only' }
    $baseHash = Get-FileDigest $base.FullName
    if ($baseHash -ne '4f3c81a2e51dc5c5d66c8b2c21d8e6480ff0ae4f6f19690aadcc8b1e6c653048') {
        throw 'Qualified base digest mismatch'
    }
    [IO.File]::Copy($base.FullName, $disk)
    [IO.FileInfo]::new($disk).IsReadOnly = $false
    if ((Get-FileDigest $disk) -ne $baseHash) { throw 'Copied boot disk digest mismatch' }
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
    if ($arguments -match '[\s"]') { throw 'Unexpected separator in A6 argument' }
    [IO.File]::WriteAllLines($definition, [string[]]$arguments, [Text.Encoding]::ASCII)
    Add-Receipt ('definition_sha256=' + (Get-FileDigest $definition))
    $launch = [Diagnostics.ProcessStartInfo]::new()
    $launch.FileName = $emu
    $launch.Arguments = $arguments -join ' '
    $launch.WorkingDirectory = "$runtime/bin"
    $launch.UseShellExecute = $false
    $launch.RedirectStandardOutput = $true
    $launch.RedirectStandardError = $true
    $systemRoot = [IO.Path]::GetDirectoryName([Environment]::SystemDirectory)
    $childEnvironment = $launch.EnvironmentVariables
    $childEnvironment.Clear()
    $childEnvironment['SystemRoot'] = $systemRoot
    $childEnvironment['Path'] = "$systemRoot\System32;$systemRoot"
    $childEnvironment['TEMP'] = $root
    $childEnvironment['TMP'] = $root

    $stdoutFile = [IO.FileStream]::new($stdoutPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write,
        [IO.FileShare]::Read, 4096, [IO.FileOptions]::Asynchronous)
    $stderrFile = [IO.FileStream]::new($stderrPath, [IO.FileMode]::CreateNew, [IO.FileAccess]::Write,
        [IO.FileShare]::Read, 4096, [IO.FileOptions]::Asynchronous)
    $process = [Diagnostics.Process]::new()
    $process.StartInfo = $launch
    Add-Receipt ('start_utc=' + [DateTime]::UtcNow.ToString('o'))
    $started = $process.Start()
    if (!$started) { throw 'QEMU did not start' }
    $stdoutPipe = $process.StandardOutput.BaseStream
    $stderrPipe = $process.StandardError.BaseStream
    $logCopies += $stdoutPipe.CopyToAsync($stdoutFile)
    $logCopies += $stderrPipe.CopyToAsync($stderrFile)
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
        $peer = @(Get-NetTCPConnection -OwningProcess $process.Id -State Established -LocalAddress '127.0.0.1' `
            -LocalPort $port -RemoteAddress '127.0.0.1' -RemotePort $client.Client.LocalEndPoint.Port -ErrorAction SilentlyContinue)
        if ($process.HasExited -or $peer.Count -ne 1) { throw 'Connected QMP peer was not the owned QEMU process' }
        $stream = $client.GetStream()
        $reader = New-Object IO.StreamReader($stream)
        $writer = New-Object IO.StreamWriter($stream)
        $writer.AutoFlush = $true
        $hello = Read-Qmp $reader 7000
        Append-Line $qmpLog $hello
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
            Append-Line $qmpLog $line
            $event = $line | ConvertFrom-Json
            if ($event.event -eq 'SHUTDOWN' -and $event.data.guest -and $event.data.reason -eq 'guest-shutdown') {
                $shutdown = $true
                break
            }
        }
        if (!$shutdown -or !$process.WaitForExit(20000)) { throw 'No verified guest shutdown' }
    } finally {
        $client.Dispose()
    }
    Add-Receipt ('stop_utc=' + [DateTime]::UtcNow.ToString('o'))
    if ($process.ExitCode -ne 0) { throw ('QEMU exit=' + $process.ExitCode) }
    $logDrainAttempted = $true
    if (![Threading.Tasks.Task]::WaitAll($logCopies, 20000)) { throw 'QEMU output did not close' }
    $stdoutFile.Flush()
    $stderrFile.Flush()
    foreach ($handle in $verifiedFiles) { $handle.Dispose() }
    $verifiedFiles.Clear()
    Add-Receipt ('qmp_sha256=' + (Get-FileDigest $qmpLog))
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
    Add-Receipt ('copy_sha256=' + (Get-FileDigest $blob))
    Add-Receipt 'result=copied'
} catch {
    Add-Receipt ('error=' + $_.Exception.Message)
    throw
} finally {
    try {
        if ($started -and !$process.HasExited) {
            try { $process.Kill() } catch { if (!$process.HasExited) { throw } }
            if (!$process.WaitForExit(20000)) { throw 'QEMU did not exit after termination' }
        }
        if ($logCopies.Count -and !$logDrainAttempted -and
            ![Threading.Tasks.Task]::WaitAll($logCopies, 20000)) { throw 'QEMU output did not close' }
    } finally {
        foreach ($resource in @($stdoutPipe, $stderrPipe, $stdoutFile, $stderrFile, $process)) {
            if ($resource) { $resource.Dispose() }
        }
        foreach ($handle in $verifiedFiles) { $handle.Dispose() }
    }
}
