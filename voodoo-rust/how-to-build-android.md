## Build for android

```cmd
 cargo ndk -t arm64-v8a build --release
```


```cmd
cmake -S Build -B Build/Voodoo/Android/arm64-v8a -G Ninja -DCMAKE_TOOLCHAIN_FILE="H:\system-support\android-sdk\ndk\27.2.12479018\build\cmake\android.toolchain.cmake" 
  -DANDROID_PLATFORM=android-26
  -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-26 -DCMAKE_BUILD_TYPE=Release -DTARGET_HELLO_WORLD=OFF -DTARGET_SAMPLES=OFF -DTARGET_VIEWER=OFF

cmake --build Build/Voodoo/Android/arm64-v8a --config Release --target Jolt
```


To log crash on device : 
```bash
adb logcat -b all -v threadtime > voodoo-android-crash.txt
```