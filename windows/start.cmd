@echo off
rem MCPfile - iniciador para Windows
rem Uso: windows\start.cmd --root C:\Users\SeuUsuario [--http 8080]
setlocal
node "%~dp0..\main\server.js" %*
