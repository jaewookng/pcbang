@echo off
rem Starts the PC bang server on the counter PC. Needs Python 3.11 or newer from python.org.
rem The first start downloads what it needs, later ones work without internet.
title PC Bang server
cd /d "%~dp0server"
if not exist ".venv\ready" (
  py -3 -m venv .venv || goto failed
  .venv\Scripts\python -m pip install --quiet --editable . || goto failed
  echo ok> ".venv\ready"
)
.venv\Scripts\python -m pcbang %*
if not errorlevel 1 exit /b 0

:failed
echo.
echo The server stopped. The reason is above.
pause
exit /b 1
