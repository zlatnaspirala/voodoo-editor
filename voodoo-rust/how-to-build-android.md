## Build for android

```cmd
 cargo ndk -t arm64-v8a build --release
```



cmake -S Build -B Build/Voodoo/Android/arm64-v8a -G Ninja -DCMAKE_TOOLCHAIN_FILE="H:\system-support\android-sdk\ndk\27.2.12479018\build\cmake\android.toolchain.cmake" 
  -DANDROID_ABI=arm64-v8a -DANDROID_PLATFORM=android-26 -DCMAKE_BUILD_TYPE=Release -DTARGET_HELLO_WORLD=OFF -DTARGET_SAMPLES=OFF -DTARGET_VIEWER=OFF


```
cmake -S JoltPhysics/Build -B JoltPhysics/Build/Voodoo/Android/arm64-v8a -DANDROID_ABI=arm64-v8a -DCMAKE_BUILD_TYPE=Release
cmake --build JoltPhysics/Build/Voodoo/Android/arm64-v8a --config Release
```