using System.Net;
using Confluo.Core.Matrix;
using Confluo.Core.Models;
using Confluo.Core.Security;
using Confluo.Core.ViewModels;
using Xunit;

namespace Confluo.Core.Tests;

public sealed partial class ConfluoViewModelTests
{
    private sealed class FailingClearCredentialStore(SessionCredentials stored) : ICredentialStore
    {
        public Task<SessionCredentials?> LoadAsync(CancellationToken cancellationToken = default) =>
            Task.FromResult<SessionCredentials?>(stored);

        public Task SaveAsync(SessionCredentials credentials, CancellationToken cancellationToken = default) =>
            Task.CompletedTask;

        public Task ClearAsync(CancellationToken cancellationToken = default) =>
            throw new IOException("credential vault locked");
    }

    [Fact]
    public async Task SyncLoop_OnRevokedTokenWhenClearingStoreFails_StillReturnsToLoginAndReportsFailure()
    {
        var fake = new FakeMatrixClient();
        fake.SyncHandler = (_, _, _) =>
            throw new MatrixApiException("Invalid access token passed.", HttpStatusCode.Unauthorized, "M_UNKNOWN_TOKEN", isSoftLogout: false);

        using var vm = new ConfluoViewModel(fake, new FailingClearCredentialStore(SavedSession));
        var endedSession = ObserveEndedSession(vm);

        Assert.True(await vm.TryRestoreSessionAsync());
        var notice = await endedSession;

        Assert.False(vm.IsAuthenticated);
        Assert.StartsWith(ConfluoViewModel.SessionRevokedMessage, notice.Message);
        Assert.Contains("credential vault locked", notice.Message);
        Assert.Equal(notice.Message, vm.ErrorMessage);
    }
}
