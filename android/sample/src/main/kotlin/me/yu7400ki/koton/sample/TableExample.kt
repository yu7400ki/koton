package me.yu7400ki.koton.sample

import me.yu7400ki.koton.Caption
import me.yu7400ki.koton.Document
import me.yu7400ki.koton.ParagraphFormat
import me.yu7400ki.koton.TableRules
import me.yu7400ki.koton.TextAlignment
import me.yu7400ki.koton.buildDocument

private const val PARAGRAPH = "　朝の窓辺で、遠い灯台が静かに時を刻んでいた。"

private val mornings = listOf("海は静か", "港に船が三つ", "波が明るく、山の葉が石のように光る")
private val nights = listOf("星が見える", "月の光で道が明るい")

/** Returns paragraphs around a table that goes on to the next page. */
fun documentWithTable(): Document = buildDocument {
    repeat(6) { paragraph(PARAGRAPH) }
    caption(
        Caption.OfNext,
        "灯台から見た海と空",
        ParagraphFormat(scale = 0.8f, alignment = TextAlignment.Center, linesBefore = 1)
    )
    table(
        headerColumns = 1,
        alignments = listOf(TextAlignment.Center),
        rules = TableRules.Grid
    ) {
        headerRow("月", "朝の海", "夜の空")
        for (month in 1..12) {
            row("${month}月", mornings[month % mornings.size], nights[month % nights.size])
        }
    }
    repeat(20) { paragraph(PARAGRAPH) }
}
