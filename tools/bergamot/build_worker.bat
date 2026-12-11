@echo off
setlocal
call "D:\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set CMAKE=D:\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe
"%CMAKE%" --build D:\bergamot-lab\bwin --target bergamot-worker -j 4
if errorlevel 1 ( echo BUILD_FAIL & exit /b 1 )
echo BUILD_OK
exit /b 0