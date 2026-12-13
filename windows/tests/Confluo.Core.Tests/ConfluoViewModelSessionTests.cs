using System.Net;
using Confluo.Core.Matrix;
using Confluo.Core.Models;
using Confluo.Core.ViewModels;
using Xunit;

namespace Confluo.Core.Tests;

public sealed partial class ConfluoViewModelTests
{
    private static readonly SessionCredentials SavedSession =
        new("https://matrix.example.org", "@me:example.org", "tok_saved", "DEV1");

    private static SyncResult EmptySyncResult(string nextBatch) =>
        new(nextBatch, Array.Empty<RoomSyncUpdate>(), Array.Empty<string>(), Array.Empty<string>());

    private static Task<SessionEndedNotice> ObserveEndedSession(ConfluoViewModel vm)
    {
        var ended = new TaskCompletionSource<SessionEndedNotice>(TaskCreationOptions.RunContinuationsAsynchronously);
        vm.PropertyChanged += (_, e) =>
        {
            if (e.PropertyName == nameof(ConfluoViewModel.EndedSessionNotice) && vm.EndedSessionNotice is { } notice)
            {
                ended.TrySetResult(notice);
            }
        };
        return ended.Task.WaitAsync(TimeSpan.FromSeconds(5));
    }

    [Fact]
    public async Task SyncLoop_OnRevokedToken_ClearsSessionStopsLoopAndAllowsNewLogin()
    {
        var fake = new FakeMatrixClient();
        var store = new InMemoryCredentialStore();
        await store.SaveAsync(SavedSession);
        var syncCalls = 0;
        fake.SyncHandler = (_, _, _) =>
        {
            Interlocked.Increment(ref syncCalls);
            throw new MatrixApiException("Invalid access token passed.", HttpStatusCode.Unauthorized, "M_UNKNOWN_TOKEN", isSoftLogout: false);
        };

        using var vm = new ConfluoViewModel(fake, store);
        var endedSession = ObserveEndedSession(vm);

        Assert.True(await vm.TryRestoreSessionAsync());
        var notice = await endedSession;
        await Task.Delay(200);

        Assert.Equal(ConfluoViewModel.SessionRevokedMessage, notice.Message);
        Assert.Null(notice.HomeserverUrl);
        Assert.Null(notice.UserId);
        Assert.Null(store.Stored);
        Assert.False(vm.IsAuthenticated);
        Assert.Equal(SyncStatus.Disconnected, vm.SyncStatus);
        Assert.Equal(ConfluoViewModel.SessionRevokedMessage, vm.ErrorMessage);
        Assert.Equal(1, Volatile.Read(ref syncCalls));

        var resumedSync = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        fake.SyncHandler = (_, _, ct) =>
        {
            resumedSync.TrySetResult(true);
            return Task.Delay(Timeout.Infinite, ct).ContinueWith(_ => EmptySyncResult("batch_next"), ct);
        };

        Assert.True(await vm.LoginAsync("matrix.example.org", "me", "secret"));
        Assert.True(await resumedSync.Task.WaitAsync(TimeSpan.FromSeconds(5)));
        Assert.True(vm.IsAuthenticated);
        await vm.StopSyncLoopAsync();
    }

    [Fact]
    public async Task SyncLoop_OnSoftLogout_ClearsTokenAndKeepsLoginPrefill()
    {
        var fake = new FakeMatrixClient();
        var store = new InMemoryCredentialStore();
        await store.SaveAsync(SavedSession);
        fake.SyncHandler = (_, _, _) =>
            throw new MatrixApiException("Token expired", HttpStatusCode.Unauthorized, "M_UNKNOWN_TOKEN", isSoftLogout: true);

        using var vm = new ConfluoViewModel(fake, store);
        var endedSession = ObserveEndedSession(vm);

        Assert.True(await vm.TryRestoreSessionAsync());
        var notice = await endedSession;

        Assert.Equal(ConfluoViewModel.SessionExpiredMessage, notice.Message);
        Assert.Equal(SavedSession.HomeserverUrl, notice.HomeserverUrl);
        Assert.Equal(SavedSession.UserId, notice.UserId);
        Assert.Null(store.Stored);
        Assert.False(vm.IsAuthenticated);
    }

    [Fact]
    public async Task SyncLoop_OnForbidden_KeepsSessionAndRetries()
    {
        var fake = new FakeMatrixClient();
        var store = new InMemoryCredentialStore();
        await store.SaveAsync(SavedSession);
        var syncCalls = 0;
        var retried = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        fake.SyncHandler = (_, _, ct) =>
        {
            if (Interlocked.Increment(ref syncCalls) == 1)
            {
                throw new MatrixApiException("Forbidden", HttpStatusCode.Forbidden, "M_FORBIDDEN", isSoftLogout: false);
            }

            retried.TrySetResult(true);
            return Task.Delay(Timeout.Infinite, ct).ContinueWith(_ => EmptySyncResult("batch_next"), ct);
        };

        using var vm = new ConfluoViewModel(fake, store);
        Assert.True(await vm.TryRestoreSessionAsync());
        Assert.True(await retried.Task.WaitAsync(TimeSpan.FromSeconds(5)));
        await vm.StopSyncLoopAsync();

        Assert.NotNull(store.Stored);
        Assert.True(vm.IsAuthenticated);
        Assert.Null(vm.EndedSessionNotice);
    }

    [Fact]
    public async Task LogoutAsync_WaitsForRunningSyncBeforeClearingStore()
    {
        var fake = new FakeMatrixClient();
        var store = new InMemoryCredentialStore();
        var syncEntered = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        var releaseSync = new TaskCompletionSource<bool>(TaskCreationOptions.RunContinuationsAsynchronously);
        fake.SyncHandler = async (_, _, _) =>
        {
            syncEntered.TrySetResult(true);
            await releaseSync.Task;
            return EmptySyncResult("batch_late");
        };

        using var vm = new ConfluoViewModel(fake, store);
        Assert.True(await vm.LoginAsync("matrix.example.org", "me", "secret"));
        await syncEntered.Task.WaitAsync(TimeSpan.FromSeconds(5));

        var logout = vm.LogoutAsync();
        await Task.Delay(150);
        Assert.False(logout.IsCompleted);

        releaseSync.TrySetResult(true);
        await logout.WaitAsync(TimeSpan.FromSeconds(5));

        Assert.Null(store.Stored);
        Assert.False(vm.IsAuthenticated);
    }
}
