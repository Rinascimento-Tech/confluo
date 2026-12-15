package it.farnararo.confluo.data

import androidx.datastore.core.DataStore
import androidx.datastore.preferences.core.MutablePreferences
import androidx.datastore.preferences.core.Preferences
import androidx.datastore.preferences.core.edit
import kotlinx.serialization.KSerializer
import kotlinx.serialization.builtins.ListSerializer
import kotlinx.serialization.json.Json

internal class JsonListPreference<T>(
    private val key: Preferences.Key<String>,
    itemSerializer: KSerializer<T>,
    private val json: Json,
) {
    private val listSerializer = ListSerializer(itemSerializer)

    fun read(prefs: Preferences): List<T> {
        val raw = prefs[key] ?: return emptyList()
        return runCatching { json.decodeFromString(listSerializer, raw) }.getOrDefault(emptyList())
    }

    fun write(prefs: MutablePreferences, items: List<T>) {
        if (items.isEmpty()) {
            prefs.remove(key)
        } else {
            prefs[key] = json.encodeToString(listSerializer, items)
        }
    }

    suspend fun update(dataStore: DataStore<Preferences>, transform: (List<T>) -> List<T>) {
        dataStore.edit { prefs -> write(prefs, transform(read(prefs))) }
    }
}
