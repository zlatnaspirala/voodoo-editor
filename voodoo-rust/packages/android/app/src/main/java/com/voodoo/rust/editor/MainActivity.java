package com.voodoo.rust.editor;

import com.google.androidgamesdk.GameActivity;

/**
 * Android launcher for the Voodoo Rust native editor.
 *
 * GameActivity forwards Android lifecycle and input events to android-activity;
 * the Rust android_main entry point is exported by libvoodoo_editor.so.
 */
public final class MainActivity extends GameActivity {
    static {
        System.loadLibrary("voodoo_editor");
    }
}
