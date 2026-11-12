@file:OptIn(ExperimentalTestApi::class)

package oracle

import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.focused
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.test.*
import androidx.compose.ui.unit.dp
import kotlin.test.Test
import kotlin.test.assertEquals

/** The focus observation names the focused node's own tag, or its nearest tagged ancestor's. */
class FocusedTagTest {
    private fun focusedTagOf(tagged: Boolean): String? {
        var tag: String? = "unset"
        runSkikoComposeUiTest {
            val focus = FocusRequester()
            setContent {
                Box(Modifier.testTag("outer")) {
                    Box(Modifier.testTag("box")) {
                        val inner = Modifier.size(10.dp).focusRequester(focus).focusable()
                        Box(if (tagged) inner.testTag("inner") else inner)
                    }
                }
            }
            runOnIdle { focus.requestFocus() }
            waitForIdle()
            tag = focusedTag()
        }
        return tag
    }

    @Test
    fun aFocusedNodeWithoutATagReportsItsNearestTaggedAncestor() = assertEquals("box", focusedTagOf(tagged = false))

    @Test
    fun aFocusedNodeWithATagReportsItsOwn() = assertEquals("inner", focusedTagOf(tagged = true))

    /**
     * A node can set the semantics flag `focused` without having input focus: Jewel's
     * SelectableLazyColumn sets it on each list's anchor row (#207). The observation names the node
     * that really has focus, even when such a node comes first in the tree.
     */
    @Test
    fun aNodeFlaggedFocusedWithoutInputFocusIsNotTheFocus() {
        var tag: String? = "unset"
        runSkikoComposeUiTest {
            val focus = FocusRequester()
            setContent {
                Box {
                    Box(Modifier.testTag("flagged").size(10.dp).semantics { focused = true })
                    Box(Modifier.testTag("real").size(10.dp).focusRequester(focus).focusable())
                }
            }
            runOnIdle { focus.requestFocus() }
            waitForIdle()
            tag = focusedTag()
        }
        assertEquals("real", tag)
    }

    @Test
    fun nothingFocusedReportsNoTag() {
        var tag: String? = "unset"
        runSkikoComposeUiTest {
            setContent { Box(Modifier.testTag("box").size(10.dp)) }
            waitForIdle()
            tag = focusedTag()
        }
        assertEquals(null, tag)
    }
}
