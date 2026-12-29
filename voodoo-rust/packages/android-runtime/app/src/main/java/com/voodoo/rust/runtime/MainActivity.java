package com.voodoo.rust.runtime;

import android.os.Bundle;
import android.util.Log;

import com.google.androidgamesdk.GameActivity;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Standalone game Runtime launcher. It stages the packaged project and assets
 * into app-private storage before the Rust runtime starts.
 */
public final class MainActivity extends GameActivity {
    private static final String TAG = "VoodooRuntime";
    private static final String ASSET_ROOT = "voodoo-runtime";

    static {
        System.loadLibrary("voodoo_runtime");
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        File runtimeRoot = new File(getFilesDir(), ASSET_ROOT);
        try {
            // Keep app-private content an exact mirror of this APK. Without clearing it,
            // assets removed from a newer package can survive an app upgrade indefinitely.
            deleteRecursively(runtimeRoot);
            copyAssetDirectory(ASSET_ROOT, runtimeRoot);
            File project = new File(runtimeRoot, "projects/voodoo-runtime-project.json");
            if (!project.isFile() || project.length() == 0) {
                throw new IOException("Packaged Runtime project is missing or empty: " + project);
            }
            Log.i(TAG, "Staged APK content package=" + getPackageName()
                    + " project=" + project.getAbsolutePath()
                    + " bytes=" + project.length());
        } catch (IOException error) {
            Log.e(TAG, "Could not stage packaged Runtime project/assets", error);
            throw new IllegalStateException("Could not stage Voodoo Runtime content", error);
        }
        super.onCreate(savedInstanceState);
    }

    private void deleteRecursively(File file) throws IOException {
        if (!file.exists()) {
            return;
        }
        if (file.isDirectory()) {
            File[] children = file.listFiles();
            if (children == null) {
                throw new IOException("Could not list " + file);
            }
            for (File child : children) {
                deleteRecursively(child);
            }
        }
        if (!file.delete()) {
            throw new IOException("Could not remove stale Runtime content: " + file);
        }
    }

    private void copyAssetDirectory(String assetPath, File destination) throws IOException {
        String[] children = getAssets().list(assetPath);
        if (children == null || children.length == 0) {
            File parent = destination.getParentFile();
            if (parent != null && !parent.exists() && !parent.mkdirs()) {
                throw new IOException("Could not create " + parent);
            }
            try (InputStream input = getAssets().open(assetPath);
                 OutputStream output = new FileOutputStream(destination)) {
                byte[] buffer = new byte[16 * 1024];
                int count;
                while ((count = input.read(buffer)) != -1) {
                    output.write(buffer, 0, count);
                }
            }
            return;
        }

        if (!destination.exists() && !destination.mkdirs()) {
            throw new IOException("Could not create " + destination);
        }
        for (String child : children) {
            copyAssetDirectory(assetPath + "/" + child, new File(destination, child));
        }
    }
}
