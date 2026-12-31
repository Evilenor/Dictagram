# The source is public: hiding names protects nothing and makes a crash report unreadable.
# R8 still shrinks and optimizes.
-dontobfuscate
-keepattributes SourceFile,LineNumberTable
