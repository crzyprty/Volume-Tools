@echo off
setlocal
cd /d "%~dp0.." || exit /b 1

set "STORE_FEATURES="
if /i "%~1"=="--store" (
    if not defined VT_SIGNING_THUMBPRINT (
        echo ERROR: --store requires VT_SIGNING_THUMBPRINT.
        exit /b 1
    )
    if not defined VT_TIMESTAMP_URL (
        echo ERROR: --store requires VT_TIMESTAMP_URL.
        exit /b 1
    )
    powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\verify-store-setup.ps1" -DriverOnly
    if errorlevel 1 exit /b 1
    set "STORE_FEATURES=--features volume-tools/store"
) else if not "%~1"=="" (
    echo Usage: build-setup.cmd [--store]
    exit /b 1
)

powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\prepare-vad.ps1"
if errorlevel 1 exit /b 1
powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\prepare-ort.ps1"
if errorlevel 1 exit /b 1
echo [1/3] Building Rust workspace (release)...
set "VT_SAVED_CL=%_CL_%"
set "_CL_=%_CL_% /Z7"
cargo build --release --manifest-path crates\volume-tools-asr\Cargo.toml --target-dir target --locked
if %ERRORLEVEL% neq 0 exit /b %ERRORLEVEL%
set "_CL_=%VT_SAVED_CL%"
cargo build --release --workspace --locked %STORE_FEATURES%
if %ERRORLEVEL% neq 0 exit /b %ERRORLEVEL%

certutil -hashfile "target\release\sherpa-onnx-c-api.dll" SHA256 | findstr /I "31E8F5556639C8688DEE865499F7684F40751BF4B7FFBC506BFDD5D1181991E4" >nul
if errorlevel 1 exit /b 1
rem Use the same verified runtime for the portable executable and Setup.
copy /Y "target\inference\*.dll" "target\release\" >nul || exit /b 1
echo [2/3] Testing Rust audio router DSP...
target\release\volume-tools-router.exe --self-test
if %ERRORLEVEL% neq 0 exit /b %ERRORLEVEL%

set "ISCC="
for /f "delims=" %%I in ('where ISCC.exe 2^>nul') do if not defined ISCC set "ISCC=%%I"
if not defined ISCC if exist "%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe" set "ISCC=%LOCALAPPDATA%\Programs\Inno Setup 6\ISCC.exe"
if not defined ISCC if exist "%USERPROFILE%\AppData\Local\Programs\Inno Setup 6\ISCC.exe" set "ISCC=%USERPROFILE%\AppData\Local\Programs\Inno Setup 6\ISCC.exe"
if not defined ISCC if exist "%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles(x86)%\Inno Setup 6\ISCC.exe"
if not defined ISCC if exist "%ProgramFiles%\Inno Setup 6\ISCC.exe" set "ISCC=%ProgramFiles%\Inno Setup 6\ISCC.exe"
if not defined ISCC (
    echo ERROR: Inno Setup ISCC.exe not found.
    exit /b 1
)

if defined VT_SIGNING_THUMBPRINT (
    if not defined STORE_FEATURES (
        powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\verify-store-setup.ps1" -DriverOnly
        if errorlevel 1 exit /b 1
    )
    for %%F in (volume-tools.exe volume-tools-asr.exe conf.exe) do (
        powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\sign-package.ps1" "target\release\%%F"
        if errorlevel 1 exit /b 1
    )
)

echo [3/3] Building Windows installer setup...
if not exist "..\dist" mkdir "..\dist"
"%ISCC%" /Q installer\VolumeTools.iss
if %ERRORLEVEL% neq 0 exit /b %ERRORLEVEL%

if not exist "..\dist\VolumeTools-Setup.exe" exit /b 1

copy /y "..\dist\VolumeTools-Setup.exe" "..\dist\VolumeTools-Setup-Test.exe" >nul || exit /b 1
if defined VT_SIGNING_THUMBPRINT (
    powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\sign-package.ps1" "..\dist\VolumeTools-Setup.exe"
    if errorlevel 1 exit /b 1
    powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\verify-store-setup.ps1"
    if errorlevel 1 exit /b 1
) else (
    echo Local build only - no public publisher signature.
)
if defined VT_TEST_SIGNING_THUMBPRINT (
    powershell -NoProfile -ExecutionPolicy RemoteSigned -File "scripts\sign-package.ps1" "..\dist\VolumeTools-Setup-Test.exe" -TestBuild
    if errorlevel 1 exit /b 1
)
echo Built both installers in dist.
exit /b 0
