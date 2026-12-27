## Build for android

```cmd
 cargo ndk -t arm64-v8a build --release
```

```
cmake -S JoltPhysics/Build -B JoltPhysics/Build/Voodoo/Android/arm64-v8a -DANDROID_ABI=arm64-v8a -DCMAKE_BUILD_TYPE=Release
cmake --build JoltPhysics/Build/Voodoo/Android/arm64-v8a --config Release
```