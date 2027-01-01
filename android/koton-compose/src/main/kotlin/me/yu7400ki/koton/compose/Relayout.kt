package me.yu7400ki.koton.compose

/** What a reader does with a layout that is finished. */
internal enum class Outcome {
    /** Shows the layout. */
    Show,

    /** Leaves everything as it is. */
    Discard,

    /** Shows the failure in place of the text. */
    Fail
}

/**
 * Returns what to do when the layout for the conditions [finished] ended, and whether it [succeeded].
 *
 * [shown] are the conditions of the layout on the screen, or null without one, and [latest] are those that the reader
 * has now. Another layout is necessary as long as the shown conditions are not the latest ones.
 *
 * @param latestInFinishedSize the latest conditions with the font size of [finished] in place of their own.
 */
internal fun <C : Any> outcomeOf(
    shown: C?,
    finished: C,
    latest: C,
    latestInFinishedSize: C,
    succeeded: Boolean
): Outcome = when {
    finished == latest -> if (succeeded) Outcome.Show else Outcome.Fail
    latest == shown -> Outcome.Discard
    finished == latestInFinishedSize && succeeded -> Outcome.Show
    else -> Outcome.Discard
}

/** How new conditions change what a reader shows. */
internal enum class Change {
    /** Everything stays. */
    None,

    /** The text on the screen stays until the new layout is ready. */
    KeepText,

    /** The text on the screen or the failure gives way until the new layout is ready. */
    StartOver
}

/**
 * Returns what a change of the conditions from [before] to [after] does to a reader, which [hasFailed] or not.
 * [hasSameContent] is whether the documents differ at most in the sizes of images and in the formats of
 * paragraphs.
 */
internal fun <C : Any> changeOf(before: C?, after: C, hasSameContent: Boolean, hasFailed: Boolean): Change = when {
    before == after -> Change.None
    before == null || hasFailed || !hasSameContent -> Change.StartOver
    else -> Change.KeepText
}
