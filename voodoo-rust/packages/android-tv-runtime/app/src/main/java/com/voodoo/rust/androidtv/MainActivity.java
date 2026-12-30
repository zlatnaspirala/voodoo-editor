package com.voodoo.rust.androidtv;

import android.os.Bundle;
import android.util.Log;
import android.view.KeyEvent;

import com.google.androidgamesdk.GameActivity;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;

/**
 * Android TV launcher for the standalone Voodoo Runtime.
 *
 * The TV wrapper shares runtime content staging with the mobile package but
 * has its own application identity and Leanback launcher metadata.
 */
public final class MainActivity extends GameActivity {
    private static final String TAG = "VoodooAndroidTV";
    private static final String ASSET_ROOT = "voodoo-runtime";

    static {
        System.loadLibrary("voodoo_runtime");
    }

    /**
     * Keep TV remote events flowing to GameActivity's native input pipeline.
     * This lightweight trace makes it possible to confirm which key codes a
     * physical remote emits without consuming or remapping events in Java.
     */
    @Override
    public boolean dispatchKeyEvent(KeyEvent event) {
        int keyCode = event.getKeyCode();
        if (keyCode == KeyEvent.KEYCODE_DPAD_UP
                || keyCode == KeyEvent.KEYCODE_DPAD_DOWN
                || keyCode == KeyEvent.KEYCODE_DPAD_LEFT
                || keyCode == KeyEvent.KEYCODE_DPAD_RIGHT
                || keyCode == KeyEvent.KEYCODE_DPAD_CENTER
                || keyCode == KeyEvent.KEYCODE_ENTER
                || keyCode == KeyEvent.KEYCODE_BACK
                || keyCode == KeyEvent.KEYCODE_BUTTON_A
                || keyCode == KeyEvent.KEYCODE_BUTTON_B
                || keyCode == KeyEvent.KEYCODE_MEDIA_PLAY_PAUSE) {
            Log.i(TAG, "TV input keyCode=" + keyCode
                    + " action=" + event.getAction()
                    + " source=" + event.getSource());
        }
        // GameActivity owns native input dispatch. Never consume these events here.
        return super.dispatchKeyEvent(event);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        File runtimeRoot = new File(getFilesDir(), ASSET_ROOT);
        try {
            // Replace stale app-private content so APK upgrades cannot retain removed assets.
            deleteRecursively(runtimeRoot);
            copyAssetDirectory(ASSET_ROOT, runtimeRoot);
            File project = new File(runtimeRoot, "projects/voodoo-runtime-project.json");
            if (!project.isFile() || project.length() == 0) {
                throw new IOException("Packaged Runtime project is missing or empty: " + project);
            }
            Log.i(TAG, "Staged TV Runtime package=" + getPackageName()
                    + " project=" + project.getAbsolutePath()
                    + " bytes=" + project.length());
        } catch (IOException error) {
            Log.e(TAG, "Could not stage packaged TV Runtime project/assets", error);
            throw new IllegalStateException("Could not stage Voodoo TV Runtime content", error);
        }
        super.onCreate(savedInstanceState);
    }

    private void deleteRecursively(File file) throws IOException {
        if (!file.exists()) return;
        if (file.isDirectory()) {
            File[] children = file.listFiles();
            if (children == null) throw new IOException("Could not list " + file);
            for (File child : children) deleteRecursively(child);
        }
        if (!file.delete()) throw new IOException("Could not remove stale TV Runtime content: " + file);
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
                while ((count = input.read(buffer)) != -1) output.write(buffer, 0, count);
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
