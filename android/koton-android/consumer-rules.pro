# The native library of JNA finds the classes, methods, and fields of JNA by their names.
-keep class com.sun.jna.** { *; }

# JNA finds the native methods, the structures, and the callbacks of the bindings by their names.
-keep class me.yu7400ki.koton.ffi.** { *; }

# These references keep the data of the fonts and the entries of the fonts that are in use, also where no code reads them.
-keepclassmembers,allowobfuscation class me.yu7400ki.koton.DocumentLayout {
    me.yu7400ki.koton.LoadedFont font;
}
-keepclassmembers,allowobfuscation class me.yu7400ki.koton.LoadedFont {
    java.util.List faces;
}
-keepclassmembers,allowobfuscation class me.yu7400ki.koton.FontFace {
    me.yu7400ki.koton.FontSource source;
    android.graphics.fonts.Font androidFont;
}

# JNA has optional support for AWT, which Android does not have.
-dontwarn java.awt.**
