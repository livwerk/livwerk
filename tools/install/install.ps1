param([string]$Source, [string]$Sha256)
$ErrorActionPreference = 'Stop'
if (!$Source -or $args.Count -or $Sha256 -notmatch '\A[0-9a-fA-F]{64}\z') {
    throw 'Usage: install.ps1 -Source FILE_OR_HTTPS_URL -Sha256 TRUSTED_64_HEX_DIGITS'
}
if ([Environment]::OSVersion.Platform -ne 'Win32NT') { throw 'Expected Windows' }
$arch = $env:PROCESSOR_ARCHITEW6432
if (!$arch) { $arch = $env:PROCESSOR_ARCHITECTURE }
switch ($arch) {
    AMD64 { $machine = 0x8664 }
    ARM64 { $machine = 0xaa64 }
    default { throw "Unsupported Windows architecture: $arch" }
}
if ($env:USERPROFILE -notmatch '^[a-z]:\\.+') { throw 'Expected local user profile' }
$bin = $env:USERPROFILE
foreach ($part in '.local','bin') {
    $bin = Join-Path $bin $part
    $folder = [IO.Directory]::CreateDirectory($bin)
    if ($folder.Attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Refusing link: $bin" }
}
$target = Join-Path $bin 'livwerk.exe'
if (Test-Path -LiteralPath $target) { throw "Already exists: $target" }
$tmp = Join-Path $bin ([IO.Path]::GetRandomFileName())
try {
    if ($Source -match '^https://') {
        Add-Type -AssemblyName System.Net.Http
        $handler = [Net.Http.HttpClientHandler]::new()
        $handler.AllowAutoRedirect = $false
        $client = [Net.Http.HttpClient]::new($handler)
        try {
            $response = $client.GetAsync($Source,[Net.Http.HttpCompletionOption]::ResponseHeadersRead).GetAwaiter().GetResult()
            try {
                if (!$response.IsSuccessStatusCode) { throw "HTTP $([int]$response.StatusCode); use a direct HTTPS URL" }
                $stream = [IO.File]::Open($tmp,'CreateNew','Write','None')
                try { $response.Content.CopyToAsync($stream).GetAwaiter().GetResult() | Out-Null }
                finally { $stream.Dispose() }
            } finally { $response.Dispose() }
        } finally { $client.Dispose() }
    } else {
        if ($Source -match '://|^[\\/]{2}') { throw 'Expected local file or HTTPS URL' }
        $item = Get-Item -LiteralPath $Source
        if ($item -isnot [IO.FileInfo]) { throw 'Expected a local file' }
        [IO.File]::Copy($item.FullName,$tmp)
    }
    if ((Get-FileHash -LiteralPath $tmp -Algorithm SHA256).Hash -ne $Sha256) { throw 'SHA256 mismatch' }
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($tmp))
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) { throw 'Expected Windows executable' }
        $reader.BaseStream.Position = 60
        $reader.BaseStream.Position = $reader.ReadUInt32()
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne $machine) {
            throw "Expected Windows $arch binary"
        }
    } finally { $reader.Dispose() }
    [IO.File]::Move($tmp,$target)
    "Installed: $target"
} finally {
    if ([IO.File]::Exists($tmp)) { Remove-Item -LiteralPath $tmp -Force }
}
