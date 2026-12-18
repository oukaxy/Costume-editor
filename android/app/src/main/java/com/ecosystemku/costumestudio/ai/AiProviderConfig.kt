package com.ecosystemku.costumestudio.ai

import android.content.Context
import kotlinx.serialization.Serializable

@Serializable
enum class AiProviderType(
    val label: String,
    val defaultBaseUrl: String,
    val defaultModel: String,
    val suggestedModels: List<String>
) {
    GEMINI(
        label = "Gemini API",
        defaultBaseUrl = "https://generativelanguage.googleapis.com/v1beta",
        defaultModel = "gemini-2.5-flash",
        suggestedModels = listOf("gemini-2.5-flash", "gemini-2.5-pro", "gemini-2.0-flash")
    ),
    OPENAI_COMPATIBLE(
        label = "OpenAI-Compatible",
        defaultBaseUrl = "https://api.openai.com/v1",
        defaultModel = "gpt-4o",
        suggestedModels = listOf("gpt-4o", "gpt-4o-mini", "gemini-2.5-flash", "claude-3-7-sonnet-latest")
    )
}

@Serializable
data class AiProviderConfig(
    val providerType: AiProviderType = AiProviderType.GEMINI,
    val baseUrl: String = providerType.defaultBaseUrl,
    val apiKey: String = "",
    val model: String = providerType.defaultModel
) {
    val isConfigured: Boolean
        get() = baseUrl.trim().isNotEmpty() && apiKey.trim().isNotEmpty() && model.trim().isNotEmpty()
}

data class AiProviderSettings(
    val activeType: AiProviderType = AiProviderType.GEMINI,
    val gemini: AiProviderConfig = AiProviderConfig(AiProviderType.GEMINI),
    val openAiCompatible: AiProviderConfig = AiProviderConfig(AiProviderType.OPENAI_COMPATIBLE)
) {
    val activeConfig: AiProviderConfig
        get() = when (activeType) {
            AiProviderType.GEMINI -> gemini
            AiProviderType.OPENAI_COMPATIBLE -> openAiCompatible
        }

    fun withUpdated(config: AiProviderConfig): AiProviderSettings = when (config.providerType) {
        AiProviderType.GEMINI -> copy(activeType = AiProviderType.GEMINI, gemini = config)
        AiProviderType.OPENAI_COMPATIBLE -> copy(
            activeType = AiProviderType.OPENAI_COMPATIBLE,
            openAiCompatible = config
        )
    }
}

class AiProviderStore(context: Context) {
    private val prefs = context.applicationContext.getSharedPreferences(
        PREFS_NAME,
        Context.MODE_PRIVATE
    )

    fun load(): AiProviderSettings {
        val activeName = prefs.getString(KEY_ACTIVE_TYPE, AiProviderType.GEMINI.name)
        val activeType = AiProviderType.entries.firstOrNull { it.name == activeName }
            ?: AiProviderType.GEMINI

        val gemini = AiProviderConfig(
            providerType = AiProviderType.GEMINI,
            baseUrl = prefs.getString(KEY_GEMINI_URL, AiProviderType.GEMINI.defaultBaseUrl)
                ?: AiProviderType.GEMINI.defaultBaseUrl,
            apiKey = prefs.getString(KEY_GEMINI_KEY, "") ?: "",
            model = prefs.getString(KEY_GEMINI_MODEL, AiProviderType.GEMINI.defaultModel)
                ?: AiProviderType.GEMINI.defaultModel
        )
        val openAi = AiProviderConfig(
            providerType = AiProviderType.OPENAI_COMPATIBLE,
            baseUrl = prefs.getString(KEY_OPENAI_URL, AiProviderType.OPENAI_COMPATIBLE.defaultBaseUrl)
                ?: AiProviderType.OPENAI_COMPATIBLE.defaultBaseUrl,
            apiKey = prefs.getString(KEY_OPENAI_KEY, "") ?: "",
            model = prefs.getString(KEY_OPENAI_MODEL, AiProviderType.OPENAI_COMPATIBLE.defaultModel)
                ?: AiProviderType.OPENAI_COMPATIBLE.defaultModel
        )
        return AiProviderSettings(
            activeType = activeType,
            gemini = gemini,
            openAiCompatible = openAi
        )
    }

    fun save(settings: AiProviderSettings) {
        prefs.edit()
            .putString(KEY_ACTIVE_TYPE, settings.activeType.name)
            .putString(KEY_GEMINI_URL, settings.gemini.baseUrl.trim())
            .putString(KEY_GEMINI_KEY, settings.gemini.apiKey.trim())
            .putString(KEY_GEMINI_MODEL, settings.gemini.model.trim())
            .putString(KEY_OPENAI_URL, settings.openAiCompatible.baseUrl.trim())
            .putString(KEY_OPENAI_KEY, settings.openAiCompatible.apiKey.trim())
            .putString(KEY_OPENAI_MODEL, settings.openAiCompatible.model.trim())
            .apply()
    }

    companion object {
        private const val PREFS_NAME = "rem_costume_ai_provider_prefs"
        private const val KEY_ACTIVE_TYPE = "active_provider_type"
        private const val KEY_GEMINI_URL = "gemini_base_url"
        private const val KEY_GEMINI_KEY = "gemini_api_key"
        private const val KEY_GEMINI_MODEL = "gemini_model"
        private const val KEY_OPENAI_URL = "openai_base_url"
        private const val KEY_OPENAI_KEY = "openai_api_key"
        private const val KEY_OPENAI_MODEL = "openai_model"
    }
}
