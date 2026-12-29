# The native library of JNA finds the classes, methods, and fields of JNA by their names.
-keep class com.sun.jna.** { *; }

# JNA finds the native methods, the structures, and the callbacks of the bindings by their names.
-keep class me.yu7400ki.koton.ffi.** { *; }

# JNA has optional support for AWT, which Android does not have.
-dontwarn java.awt.**
