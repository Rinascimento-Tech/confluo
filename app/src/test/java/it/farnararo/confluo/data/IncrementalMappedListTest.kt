package it.farnararo.confluo.data

import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class IncrementalMappedListTest {

    private data class Item(val id: String, val text: String)

    @Test
    fun setAndPushOnlyMapTouchedEntriesAndPreserveUnchangedInstances() {
        var mapCalls = 0
        val list = IncrementalMappedList<Pair<String, String>?, Item> { raw ->
            mapCalls++
            raw?.let { Item(it.first, it.second) }
        }

        list.reset(listOf("1" to "a", null, "2" to "b"))
        assertEquals(3, mapCalls)
        val initial = list.snapshot()
        assertEquals(listOf(Item("1", "a"), Item("2", "b")), initial)

        // Updating index 2 (e.g. a read receipt or edit) must only call mapper once and keep Item("1","a") identical.
        list.set(2, "2" to "b-edited")
        assertEquals(4, mapCalls)
        val afterSet = list.snapshot()
        assertEquals(listOf(Item("1", "a"), Item("2", "b-edited")), afterSet)
        assertSame(initial[0], afterSet[0])

        // Appending and removing should not re-map untouched elements.
        list.pushBack("3" to "c")
        assertEquals(5, mapCalls)
        list.remove(1) // remove the null entry
        assertEquals(5, mapCalls)
        assertEquals(listOf(Item("1", "a"), Item("2", "b-edited"), Item("3", "c")), list.snapshot())

        list.popFront()
        assertEquals(5, mapCalls)
        assertEquals(listOf(Item("2", "b-edited"), Item("3", "c")), list.snapshot())

        list.truncate(1)
        assertEquals(5, mapCalls)
        assertEquals(listOf(Item("2", "b-edited")), list.snapshot())
    }
}
