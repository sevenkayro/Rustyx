@echo off
cd /d "%~dp0"
set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"

if not exist "target\release\rustyx.exe" (
    echo Building Rustyx... first build may take a few minutes.
    cargo build --release > "build_log.txt" 2>&1
    if errorlevel 1 (
        echo.
        echo Build failed! See build_log.txt for details.
        type "build_log.txt"
        pause
        exit /b 1
    )
)

start "" "target\release\rustyx.exe"
