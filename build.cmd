@echo off
setlocal
cd /d "%~dp0"
set "CSC=%SystemRoot%\Microsoft.NET\Framework64\v4.0.30319\csc.exe"
if not exist "%CSC%" set "CSC=%SystemRoot%\Microsoft.NET\Framework\v4.0.30319\csc.exe"
if not exist "%CSC%" (
    echo .NET Framework C# compiler not found.
    exit /b 1
)
if not exist bin mkdir bin
set "FLAGS=/nologo /codepage:65001 /optimize+"
set "SENSORS=src\Battery.cs src\Bluetooth.cs src\Logitech.cs"
"%CSC%" %FLAGS% /out:bin\BatteryTests.exe %SENSORS% tests\BatteryTests.cs
if errorlevel 1 exit /b 1
bin\BatteryTests.exe
if errorlevel 1 exit /b 1
"%CSC%" %FLAGS% /out:bin\MakeIcon.exe %SENSORS% src\Art.cs tools\MakeIcon.cs
if errorlevel 1 exit /b 1
bin\MakeIcon.exe
if errorlevel 1 exit /b 1
"%CSC%" %FLAGS% /target:winexe /win32icon:src\mouse.ico /out:bin\MouseBattery.exe src\*.cs
if errorlevel 1 exit /b 1
echo Built bin\MouseBattery.exe
