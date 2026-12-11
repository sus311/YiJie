@echo off
call "D:\BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set CMAKE=D:\BuildTools\Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe

rem /utf-8 fixes C4819 on pathie-cpp/path.hpp under code page 936.
rem BUILD_ARCH=x86-64 matches no MSVC branch, so MSVC_BUILD_ARCH stays empty and
rem the baseline stays SSE2 -- intgemm's own runtime dispatch then picks SSE2/AVX2/AVX512.
"%CMAKE%" -S D:\bergamot-lab\srcwin -B D:\bergamot-lab\bwin ^
  -DCMAKE_BUILD_TYPE=Release ^
  -DUSE_WASM_COMPATIBLE_SOURCE=ON ^
  -DSSPLIT_USE_INTERNAL_PCRE2=ON ^
  -DCOMPILE_UNIT_TESTS=OFF ^
  -DCOMPILE_TESTS=OFF ^
  -DCMAKE_CXX_FLAGS="/DWIN32 /D_WINDOWS /W3 /GR /EHsc /utf-8" ^
  -DCMAKE_C_FLAGS="/DWIN32 /D_WINDOWS /W3 /utf-8" ^
  -DBUILD_ARCH=x86-64
if errorlevel 1 exit /b 1

"%CMAKE%" --build D:\bergamot-lab\bwin --target bergamot -j 4
exit /b %errorlevel%
