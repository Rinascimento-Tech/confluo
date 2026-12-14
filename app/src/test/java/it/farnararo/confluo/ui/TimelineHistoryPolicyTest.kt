package it.farnararo.confluo.ui

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class TimelineHistoryPolicyTest {

    @Test
    fun initialBackPaginationContinuesEvenWhenSomeSyncedMessagesExist() {
        assertTrue(
            TimelineHistoryPolicy.shouldContinueInitialBackPagination(
                visibleCount = 0,
                completedRounds = 0,
                hitTimelineStart = false,
            ),
        )
        assertTrue(
            TimelineHistoryPolicy.shouldContinueInitialBackPagination(
                visibleCount = 8,
                completedRounds = 1,
                hitTimelineStart = false,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldContinueInitialBackPagination(
                visibleCount = INITIAL_HISTORY_TARGET_VISIBLE,
                completedRounds = 1,
                hitTimelineStart = false,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldContinueInitialBackPagination(
                visibleCount = 12,
                completedRounds = INITIAL_HISTORY_MAX_ROUNDS,
                hitTimelineStart = false,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldContinueInitialBackPagination(
                visibleCount = 5,
                completedRounds = 0,
                hitTimelineStart = true,
            ),
        )
    }

    @Test
    fun autoPaginateTriggersOnlyWhenUserScrolledNearTopAndNotBusy() {
        assertTrue(
            TimelineHistoryPolicy.shouldAutoPaginateOnScroll(
                firstVisibleIndex = 2,
                totalMessageCount = 40,
                isPaginating = false,
                reachedTimelineStart = false,
                userScrolledUp = true,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldAutoPaginateOnScroll(
                firstVisibleIndex = 2,
                totalMessageCount = 40,
                isPaginating = false,
                reachedTimelineStart = false,
                userScrolledUp = false,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldAutoPaginateOnScroll(
                firstVisibleIndex = 10,
                totalMessageCount = 40,
                isPaginating = false,
                reachedTimelineStart = false,
                userScrolledUp = true,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldAutoPaginateOnScroll(
                firstVisibleIndex = 0,
                totalMessageCount = 40,
                isPaginating = true,
                reachedTimelineStart = false,
                userScrolledUp = true,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldAutoPaginateOnScroll(
                firstVisibleIndex = 0,
                totalMessageCount = 40,
                isPaginating = false,
                reachedTimelineStart = true,
                userScrolledUp = true,
            ),
        )
    }

    @Test
    fun anchorPolicySticksToBottomDuringInitialLoadAndOnNewMessagesAtBottom() {
        assertTrue(
            TimelineHistoryPolicy.shouldAnchorToBottomOnUpdate(
                isInitialAnchorActive = true,
                lastMessageChanged = false,
                nearBottom = false,
                isOwnLatest = false,
            ),
        )
        assertTrue(
            TimelineHistoryPolicy.shouldAnchorToBottomOnUpdate(
                isInitialAnchorActive = false,
                lastMessageChanged = true,
                nearBottom = true,
                isOwnLatest = false,
            ),
        )
        assertTrue(
            TimelineHistoryPolicy.shouldAnchorToBottomOnUpdate(
                isInitialAnchorActive = false,
                lastMessageChanged = true,
                nearBottom = false,
                isOwnLatest = true,
            ),
        )
        assertFalse(
            TimelineHistoryPolicy.shouldAnchorToBottomOnUpdate(
                isInitialAnchorActive = false,
                lastMessageChanged = false,
                nearBottom = false,
                isOwnLatest = false,
            ),
        )
    }
}
