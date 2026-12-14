using Confluo.Core.Matrix;
using Confluo.Core.Models;

namespace Confluo.Core.ViewModels;

public sealed partial class ConfluoViewModel
{
    public const string SessionRevokedMessage = "Sessione scaduta o revocata. Accedi di nuovo.";
    public const string SessionExpiredMessage = "Sessione scaduta. Accedi di nuovo per continuare.";

    private SessionEndedNotice? _endedSessionNotice;

    public SessionEndedNotice? EndedSessionNotice
    {
        get => _endedSessionNotice;
        private set => SetProperty(ref _endedSessionNotice, value);
    }

    public async Task StopSyncLoopAsync()
    {
        var runningSyncTask = _syncTask;
        StopSyncLoop();
        if (runningSyncTask is null)
        {
            return;
        }

        try
        {
            await runningSyncTask.ConfigureAwait(false);
        }
        catch (Exception)
        {
        }
    }

    private async Task EndInvalidatedSessionAsync(MatrixApiException sessionError, CancellationToken ct)
    {
        if (ct.IsCancellationRequested)
        {
            return;
        }

        var notice = BuildSessionEndedNotice(sessionError.IsSoftLogout);
        var clearFailureMessage = await TryClearStoredCredentialsAsync().ConfigureAwait(false);
        if (clearFailureMessage is not null)
        {
            notice = notice with { Message = $"{notice.Message} {clearFailureMessage}" };
        }

        RunOnUi(() =>
        {
            ResetSessionState();
            ErrorMessage = notice.Message;
            EndedSessionNotice = notice;
        });
    }

    private async Task<string?> TryClearStoredCredentialsAsync()
    {
        try
        {
            await _credentialStore.ClearAsync(CancellationToken.None).ConfigureAwait(false);
            return null;
        }
        catch (Exception ex)
        {
            return $"Impossibile rimuovere le credenziali salvate: {ex.Message}";
        }
    }

    private SessionEndedNotice BuildSessionEndedNotice(bool isSoftLogout)
    {
        var session = _matrixClient.CurrentSession;
        return isSoftLogout && session is not null
            ? new SessionEndedNotice(SessionExpiredMessage, session.HomeserverUrl, session.UserId)
            : new SessionEndedNotice(SessionRevokedMessage, null, null);
    }

    private void ResetSessionState()
    {
        _roomsById.Clear();
        _messagesByRoom.Clear();
        lock (_sttLock)
        {
            _transcriptionsByEventId.Clear();
            _transcribingEventIds.Clear();
            _transcriptionErrorsByEventId.Clear();
        }
        _prevBatchByRoom.Clear();
        _reachedHistoryStartRooms.Clear();
        _typingByRoom.Clear();
        _readReceiptEntriesByRoom.Clear();
        _localMarkedUnread.Clear();
        CancelAllBridgeCleanups();
        _disconnectedNetworks.Clear();
        _hiddenLeavingRoomIdsByNetwork.Clear();
        _optimisticReadTracker.ClearAll();
        _bridgeSyncTracker.Clear();
        lock (_ownGhostLock)
        {
            _ownBridgeGhostIds = new HashSet<string>(StringComparer.Ordinal);
            _confirmedOwnCustomGhosts.Clear();
        }
        _nextBatchToken = null;
        _hasCompletedInitialSync = false;

        RunOnUi(() =>
        {
            IsAuthenticated = false;
            CurrentUserId = string.Empty;
            HomeserverUrl = string.Empty;
            DeviceId = string.Empty;
            SyncStatus = SyncStatus.Disconnected;
            ActiveRoom = null;
            FilteredRooms.Clear();
            ActiveMessages.Clear();
            Bridges.Clear();
            ComposerText = string.Empty;
            ReplyToMessage = null;
            EditingMessage = null;
            ErrorMessage = null;
            EndedSessionNotice = null;
        });
    }
}
