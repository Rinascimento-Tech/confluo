package it.farnararo.confluo.data

import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import androidx.datastore.preferences.core.emptyPreferences
import androidx.datastore.preferences.core.stringPreferencesKey
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.async
import kotlinx.coroutines.awaitAll
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.yield
import kotlinx.serialization.builtins.serializer
import kotlinx.serialization.json.Json
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Test

class JsonListPreferenceTest {

    private val dataStore = SerializedInMemoryDataStore()

    private val key = stringPreferencesKey("items_json")

    private val preference = JsonListPreference(key, String.serializer(), Json)

    private suspend fun storedItems(): List<String> = preference.read(dataStore.data.first())

    @Test
    fun concurrentUpdatesKeepEveryItem() = runBlocking {
        val expected = (1..50).map { "item-$it" }

        expected.map { item ->
            async(Dispatchers.Default) { preference.update(dataStore) { it + item } }
        }.awaitAll()

        assertEquals(expected.toSet(), storedItems().toSet())
        assertEquals(expected.size, storedItems().size)
    }

    @Test
    fun updateTransformsTheStoredList() = runBlocking {
        preference.update(dataStore) { listOf("a", "b", "c") }

        preference.update(dataStore) { items -> items.filterNot { it == "b" } }

        assertEquals(listOf("a", "c"), storedItems())
    }

    @Test
    fun emptyResultRemovesTheKey() = runBlocking {
        preference.update(dataStore) { listOf("a") }

        preference.update(dataStore) { emptyList() }

        assertFalse(dataStore.data.first().contains(key))
    }

    @Test
    fun unreadableJsonReadsAsEmptyList() = runBlocking {
        dataStore.edit { it[key] = "not json" }

        assertEquals(emptyList<String>(), storedItems())
    }
}

private class SerializedInMemoryDataStore : DataStore<Preferences> {
    private val state = MutableStateFlow(emptyPreferences())
    private val writeMutex = Mutex()

    override val data: Flow<Preferences> = state

    override suspend fun updateData(transform: suspend (t: Preferences) -> Preferences): Preferences =
        writeMutex.withLock {
            val current = state.value
            yield()
            transform(current).also { state.value = it }
        }
}
