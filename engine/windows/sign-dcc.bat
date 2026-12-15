@echo off
rem For the AUTHORISED SIGNER on Windows: drag checked DCC workbooks (.xlsx) onto this file.
rem Edit the two lines below once: where your key and certificate are.
set KEY=%USERPROFILE%\dcc-signer\key.pem
set CERT=%USERPROFILE%\dcc-signer\cert.pem
set OUT=%USERPROFILE%\Documents\DCC issued
set BIN=%~dp0dcc-builder.exe
if not exist "%BIN%" ( echo dcc-builder.exe not found next to this file. & pause & exit /b 1 )
if "%~1"=="" ( echo Drag one or more .xlsx files onto this file. & pause & exit /b 1 )
findstr /c:"ENCRYPTED" "%KEY%" >nul 2>&1 && for /f "usebackq delims=" %%p in (`powershell -NoProfile -Command "$s=Read-Host 'Private key password' -AsSecureString; [Runtime.InteropServices.Marshal]::PtrToStringAuto([Runtime.InteropServices.Marshal]::SecureStringToBSTR($s))"`) do set DCC_KEY_PASSWORD=%%p
"%BIN%" build %* --sign --pdf --key "%KEY%" --cert "%CERT%" --out-dir "%OUT%"
set DCC_KEY_PASSWORD=
if errorlevel 1 ( echo. & echo Some files were NOT issued - read the messages above. ) else ( echo. & echo Done. Signed certificates are in %OUT% & start "" "%OUT%" )
pause
