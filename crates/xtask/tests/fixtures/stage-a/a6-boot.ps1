# SPDX-FileCopyrightText: 2026 Adrian Ana <adrian@adrianana.com>
# SPDX-License-Identifier: GPL-3.0-or-later
param(
    [Parameter(Mandatory)][string]$RunDirectory,
    [Parameter(Mandatory)][string]$PreparedBase,
    [Parameter(Mandatory)][string]$RuntimeRoot,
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
function Add-Receipt([string]$Line) {
    Add-Content -LiteralPath $receipt -Value $Line -Encoding ASCII
}
function Disk-Backend([string]$Node, [string]$Path, [string]$ReadOnly) {
    $unixPath = $Path.Replace('\', '/')
    "driver=file,node-name=$Node-file,filename=$unixPath,read-only=$ReadOnly"
    "driver=raw,node-name=$Node,file=$Node-file,read-only=$ReadOnly"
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
        Add-Content -LiteralPath "$root\$Mode-qmp.jsonl" -Value $line -Encoding ASCII
        $reply = $line | ConvertFrom-Json
    } while ($reply.event)
    if (!$reply.PSObject.Properties['return']) { throw "QMP $Command failed: $line" }
    $reply.return
}

try {
    Add-Receipt "mode=$Mode"
    if ((Get-FileHash -LiteralPath $inputMedia).Hash -ne $InputDigest) { throw 'Input digest mismatch' }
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
    $process = Start-Process -FilePath $emu -ArgumentList $arguments -WorkingDirectory $root -PassThru -RedirectStandardOutput "$root\$Mode-hypervisor.out" -RedirectStandardError "$root\$Mode-hypervisor.err"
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
        Add-Content -LiteralPath "$root\$Mode-qmp.jsonl" -Value $hello -Encoding ASCII
        $version = ($hello | ConvertFrom-Json).QMP.version.qemu
        if ("$($version.major).$($version.minor).$($version.micro)" -ne '11.1.3') { throw 'Unexpected QEMU version' }
        $null = Ask-Qmp 'qmp_capabilities'
        if ((Ask-Qmp 'query-status').running) { throw 'VM was not paused for inventory' }
        $blocks = @(Ask-Qmp 'query-block')
        if ($blocks.Count -ne 3 -or @($blocks | Where-Object {$_.inserted.drv -eq 'raw'}).Count -ne 3) {
            throw 'QMP did not report exactly three raw devices'
        }
        $ro = @($blocks | Where-Object {$_.inserted.ro})
        if ($ro.Count -ne 1 -or $ro[0].inserted.'node-name' -ne 'a6input') { throw 'Input device is not the single read-only backend' }
        $null = Ask-Qmp 'query-pci'
        $chardev = @(Ask-Qmp 'query-chardev')
        if ($chardev.Count -ne 1 -or $chardev[0].label -ne 'compat_monitor0' -or $chardev[0].filename -notlike 'tcp:127.0.0.1:*') {
            throw 'Unexpected character device'
        }
        $cpus = @(Ask-Qmp 'query-hotpluggable-cpus')
        if ($cpus.Count -ne 4 -or @($cpus | Where-Object { $_.'qom-path' }).Count -ne 4) { throw 'Unexpected CPU slots' }
        $tree = Ask-Qmp 'human-monitor-command' @{'command-line'='info qtree'}
        $virtio = [regex]::Matches($tree, '(?m)^\s*dev: (virtio-\S+?),') |
            ForEach-Object { $_.Groups[1].Value }
        if (($virtio -join ',') -ne 'virtio-blk-pci,virtio-blk-device,virtio-blk-pci,virtio-blk-device,virtio-blk-pci,virtio-blk-device' -or
            $tree -notmatch 'x-smi-cpu-hotplug = false' -or $tree -notmatch 'x-smi-cpu-hotunplug = false') { throw 'Unexpected guest-device tree' }
        $network = Ask-Qmp 'human-monitor-command' @{'command-line'='info network'}
        if (![string]::IsNullOrWhiteSpace($network)) { throw 'Unexpected network backend' }
        $null = Ask-Qmp 'cont'
        $limit = 5700000
        $timer = [Diagnostics.Stopwatch]::StartNew()
        $shutdown = $false
        while ($true) {
            $remaining = $limit - $timer.ElapsedMilliseconds
            if ($remaining -le 0) { break }
            $line = Read-Qmp $reader ([int]$remaining)
            if (!$line) { break }
            Add-Content -LiteralPath "$root\$Mode-qmp.jsonl" -Value $line -Encoding ASCII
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
}
