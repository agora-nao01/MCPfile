@echo off
rem MCPfile - iniciador para Windows
rem Uso: windows\start.cmd [--root C:\Users\SeuUsuario] [--stdio ^| --http 8080]
rem Sem --stdio/--http, abre a interface grafica.
setlocal
set "MAIN=%~dp0..\main"
set "BIN=%MAIN%\dist\mcpfile.exe"
if not exist "%BIN%" (
  echo Binario nao encontrado: %BIN%
  echo Compile com Rust instalado: cd /d "%MAIN%" ^&^& cargo build --release ^&^& mkdir dist ^&^& copy target\release\mcpfile.exe dist\mcpfile.exe
  exit /b 1
)
"%BIN%" %*
