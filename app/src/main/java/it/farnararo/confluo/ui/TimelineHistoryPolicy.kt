package it.farnararo.confluo.ui

internal const val INITIAL_HISTORY_TARGET_VISIBLE = 50
internal const val INITIAL_HISTORY_PAGE_SIZE: UShort = 50u
internal const val INITIAL_HISTORY_MAX_ROUNDS = 4
internal const val SCROLL_UP_PREFETCH_THRESHOLD = 4

internal object TimelineHistoryPolicy {
    fun shouldContinueInitialBackPagination(
        visibleCount: Int,
        completedRounds: Int,
        hitTimelineStart: Boolean,
    ): Boolean {
        if (hitTimelineStart) return false
        if (completedRounds >= INITIAL_HISTORY_MAX_ROUNDS) return false
        return visibleCount < INITIAL_HISTORY_TARGET_VISIBLE
    }

    fun shouldAutoPaginateOnScroll(
        firstVisibleIndex: Int,
        totalMessageCount: Int,
        isPaginating: Boolean,
        reachedTimelineStart: Boolean,
        userScrolledUp: Boolean,
    ): Boolean {
        if (!userScrolledUp || isPaginating || reachedTimelineStart) return false
        if (totalMessageCount <= 0) return false
        return firstVisibleIndex <= SCROLL_UP_PREFETCH_THRESHOLD
    }

    fun shouldAnchorToBottomOnUpdate(
        isInitialAnchorActive: Boolean,
        lastMessageChanged: Boolean,
        nearBottom: Boolean,
        isOwnLatest: Boolean,
    ): Boolean {
        if (isInitialAnchorActive) return true
        return lastMessageChanged && (nearBottom || isOwnLatest)
    }
}
