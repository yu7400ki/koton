import me.yu7400ki.koton.buildDocument

val nestedBuilders =
    buildDocument {
        paragraph {
            text("a")
            image("a", 10f, 10f) // error: DSL_SCOPE_VIOLATION
            paragraph("a") // error: DSL_SCOPE_VIOLATION
            pageBreak() // error: DSL_SCOPE_VIOLATION
            decorated {
                text("a")
                image("a") // error: DSL_SCOPE_VIOLATION
            }
            this@buildDocument.pageBreak()
        }
        image("a")
    }
