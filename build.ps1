param([switch]$Migration, [switch]$PackageOnly)
$ErrorActionPreference='Stop'
Set-Location $PSScriptRoot
$p='MouseBattery'
New-Item -ItemType Directory -Force dist | Out-Null
if(!$PackageOnly){
    cargo test --release --locked --features mouse
    if($LASTEXITCODE){throw 'Tests failed'}
    cargo build --release --locked --features mouse
    if($LASTEXITCODE){throw 'Build failed'}
    $target=if($env:CARGO_TARGET_DIR){$env:CARGO_TARGET_DIR}else{'target'}
    Copy-Item "$target/release/battery.exe" "dist/$p-x64.exe" -Force
}
if($Migration -or $PackageOnly){
    $exe=Get-Item "dist/$p-x64.exe"
    if($exe.VersionInfo.OriginalFilename -ne "$p.exe" -or $exe.VersionInfo.FileVersion -ne '2.1.0'){throw 'Expected native 2.1.0'}
    $sha=(Get-FileHash $exe.FullName).Hash
    "internal static class Payload {internal const string Sha256 = `"$sha`";}" | Set-Content dist/Payload.cs -Encoding ascii
    $flags=@(if($p -eq 'MouseBattery'){@('/define:MOUSE','/win32icon:mouse.ico')}else{@('/win32icon:pad.ico')})
    & "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /codepage:65001 /optimize+ @flags "/resource:dist\$p-x64.exe,native.exe" "/out:dist\$p.exe" migration\Migrate.cs dist\Payload.cs
    if($LASTEXITCODE){throw 'Migration build failed'}
}
