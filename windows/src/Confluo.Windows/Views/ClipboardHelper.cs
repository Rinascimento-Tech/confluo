using Microsoft.UI.Dispatching;
using Windows.ApplicationModel.DataTransfer;

namespace Confluo.Windows.Views;

/// <summary>
/// Copies sensitive tokens/URIs to the Windows clipboard while excluding them from
/// clipboard history and cloud sync, and clears the clipboard automatically after a timeout
/// if the same value is still present.
/// </summary>
internal static class ClipboardHelper
{
    public static readonly TimeSpan DefaultSensitiveClearDelay = TimeSpan.FromSeconds(90);

    public static void CopySensitiveText(
        string text,
        DispatcherQueue? dispatcherQueue = null,
        TimeSpan? clearAfter = null)
    {
        var pkg = new DataPackage();
        pkg.SetText(text);
        var options = new ClipboardContentOptions
        {
            IsAllowedInHistory = false,
            IsRoamable = false,
        };
        Clipboard.SetContentWithOptions(pkg, options);
        Clipboard.Flush();

        var delay = clearAfter ?? DefaultSensitiveClearDelay;
        if (delay <= TimeSpan.Zero)
        {
            return;
        }

        _ = ClearAfterDelayAsync(text, delay, dispatcherQueue);
    }

    private static async Task ClearAfterDelayAsync(
        string expectedText,
        TimeSpan delay,
        DispatcherQueue? dispatcherQueue)
    {
        try
        {
            await Task.Delay(delay).ConfigureAwait(false);
        }
        catch
        {
            return;
        }

        async Task TryClearAsync()
        {
            try
            {
                var content = Clipboard.GetContent();
                if (content is not null && content.Contains(StandardDataFormats.Text))
                {
                    var current = await content.GetTextAsync();
                    if (string.Equals(current, expectedText, StringComparison.Ordinal))
                    {
                        Clipboard.Clear();
                    }
                }
            }
            catch
            {
                // Best-effort cleanup; ignore clipboard access contention.
            }
        }

        if (dispatcherQueue is not null)
        {
            dispatcherQueue.TryEnqueue(() => _ = TryClearAsync());
        }
        else
        {
            await TryClearAsync().ConfigureAwait(false);
        }
    }
}
