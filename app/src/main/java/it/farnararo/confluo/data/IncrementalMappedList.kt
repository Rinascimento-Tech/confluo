package it.farnararo.confluo.data

/**
 * Maintains a 1-to-1 mapped projection of an indexed list updated via incremental diff operations,
 * invoking [mapper] only for newly inserted or replaced entries.
 *
 * Keeping unchanged [Mapped] instances intact avoids redundant FFI calls and lets Compose skip
 * recomposing untouched chat bubbles.
 */
internal class IncrementalMappedList<Raw, Mapped>(
    private val mapper: (Raw) -> Mapped?,
) {
    private val entries = mutableListOf<Mapped?>()

    fun reset(values: List<Raw>) {
        entries.clear()
        for (v in values) {
            entries.add(mapper(v))
        }
    }

    fun append(values: List<Raw>) {
        for (v in values) {
            entries.add(mapper(v))
        }
    }

    fun pushBack(value: Raw) {
        entries.add(mapper(value))
    }

    fun pushFront(value: Raw) {
        entries.add(0, mapper(value))
    }

    fun insert(index: Int, value: Raw) {
        val idx = index.coerceIn(0, entries.size)
        entries.add(idx, mapper(value))
    }

    fun set(index: Int, value: Raw) {
        if (index in entries.indices) {
            entries[index] = mapper(value)
        }
    }

    fun remove(index: Int) {
        if (index in entries.indices) {
            entries.removeAt(index)
        }
    }

    fun popBack() {
        if (entries.isNotEmpty()) {
            entries.removeAt(entries.lastIndex)
        }
    }

    fun popFront() {
        if (entries.isNotEmpty()) {
            entries.removeAt(0)
        }
    }

    fun truncate(length: Int) {
        val target = length.coerceAtLeast(0)
        while (entries.size > target) {
            entries.removeAt(entries.lastIndex)
        }
    }

    fun clear() {
        entries.clear()
    }

    fun snapshot(): List<Mapped> = entries.mapNotNull { it }
}
