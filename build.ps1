# Release build of zxsn on Windows (x86_64-pc-windows-gnu toolchain).
# Result: bin\sn.exe (the window program) next to this script.
$ErrorActionPreference = 'Stop'
$root = $PSScriptRoot

# Leftovers of earlier builds, which also made the console program: the Windows
# Terminal profile "sn" (the per-user fragment zxsn\sn.json; it would now open the
# window program in a terminal tab) and bin\sn-gui.exe (the window program's old
# name). Each is removed when present; a failure is reported and the build goes on.
function Remove-OldBuild([string]$bin) {
    try {
        if ($env:LOCALAPPDATA) {
            $dir = Join-Path $env:LOCALAPPDATA 'Microsoft\Windows Terminal\Fragments\zxsn'
            $file = Join-Path $dir 'sn.json'
            if (Test-Path -LiteralPath $file -PathType Leaf) {
                Remove-Item -LiteralPath $file -Force
                Write-Host "OK: removed Windows Terminal profile $file"
            }
            if ((Test-Path -LiteralPath $dir -PathType Container) -and
                -not (Get-ChildItem -LiteralPath $dir -Force)) {
                Remove-Item -LiteralPath $dir -Force
                Write-Host "OK: removed $dir"
            }
        }
    } catch {
        Write-Host "Old Windows Terminal profile not removed: $_"
    }
    try {
        $old = Join-Path $bin 'sn-gui.exe'
        if (Test-Path -LiteralPath $old -PathType Leaf) {
            Remove-Item -LiteralPath $old -Force
            Write-Host "OK: removed $old"
        }
    } catch {
        Write-Host "Old $bin\sn-gui.exe not removed: $_"
    }
}
$gnu = Join-Path $root 'gnu-tools'
$devkit = Join-Path $root '..\w64devkit'
$tools = 'bin\dlltool.exe', 'bin\x86_64-w64-mingw32-dlltool.exe', 'bin\as.exe', 'bin\windres.exe'
# The window links shlwapi (eframe opens links through it); the Rust toolchain
# has no import library for it. gui\build.rs adds gnu-tools to the library path.
$libs = 'lib\libshlwapi.a'

# Crates that use windows-sys need dlltool and as; the whole w64devkit on PATH breaks
# linking, so only these files are copied into gnu-tools. windres turns the icon
# resource (written as .res by gui\build.rs) into an object linked into sn.exe;
# without it the program builds with no icon.
New-Item -ItemType Directory -Force $gnu | Out-Null
foreach ($f in $tools + $libs) {
    if (-not (Test-Path (Join-Path $gnu (Split-Path $f -Leaf)))) {
        Copy-Item (Join-Path $devkit $f) $gnu -Force
    }
}
$env:PATH = "$gnu;$env:PATH"
# RAR support builds the UnRAR library (C++) with the crate: g++ from a MinGW-w64
# (winlibs, msvcrt build) next to the project, ..\mingw64. Linked statically.
$mingw = Join-Path $root '..\mingw64\bin'
if (Test-Path (Join-Path $mingw 'g++.exe')) {
    $env:PATH = "$gnu;$mingw;$env:PATH"
} elseif (-not (Get-Command g++ -ErrorAction SilentlyContinue)) {
    throw "No C++ compiler: put MinGW-w64 (winlibs, x86_64 msvcrt) into $(Split-Path $mingw)"
}

Push-Location $root
try {
    # cargo prints progress on stderr; do not let PowerShell treat that as an error.
    $ErrorActionPreference = 'Continue'
    & "$HOME\.cargo\bin\cargo" build --release
    $code = $LASTEXITCODE
    $ErrorActionPreference = 'Stop'
    if ($code -ne 0) { throw "cargo build failed (exit code $code)" }
    $bin = Join-Path $root 'bin'
    New-Item -ItemType Directory -Force $bin | Out-Null
    Remove-OldBuild $bin
    # A default sn.toml next to the program (portable settings); the user's own is never
    # overwritten, and an old config.cfg there stays in use (read while there is no sn.toml).
    $cfg = Join-Path $bin 'sn.toml'
    if (-not (Test-Path $cfg) -and -not (Test-Path (Join-Path $bin 'config.cfg'))) {
        Copy-Item (Join-Path $root 'assets\sn.toml') $cfg
        Write-Host "OK: $cfg"
    }
    Copy-Item (Join-Path $root 'target\release\sn.exe') (Join-Path $bin 'sn.exe') -Force
    Write-Host "OK: $bin\sn.exe"
    # The guide, the format descriptions and the byte-level spec next to the program,
    # each with its language suffix (always the current ones).
    Copy-Item (Join-Path $root 'docs\read_me.ru.md') $bin -Force
    foreach ($d in 'formats', 'formats-spec') {
        Copy-Item (Join-Path $root "docs\$d.ru.md") (Join-Path $bin "$d.ru.md") -Force
    }
    foreach ($l in 'en', 'es', 'it', 'sk', 'cz', 'pl') {
        foreach ($d in 'read_me', 'formats', 'formats-spec') {
            Copy-Item (Join-Path $root "docs\$d.$l.md") (Join-Path $bin "$d.$l.md") -Force
        }
    }
    Write-Host "OK: $bin\read_me.*.md, formats.*.md, formats-spec.*.md"
} catch {
    Write-Host $_
    exit 1
} finally {
    Pop-Location
}
