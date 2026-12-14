using Confluo.Core.Attachments;
using Confluo.Core.Models;
using Xunit;

namespace Confluo.Core.Tests;

public sealed class AttachmentPolicyTests
{
    [Fact]
    public void SanitizeFilename_BlocksPathTraversalAndInvalidChars()
    {
        var result = AttachmentPolicy.SanitizeFilename("../../etc/passwd?bad*.pdf", "application/pdf", MessageKind.File);
        Assert.DoesNotContain("/", result);
        Assert.DoesNotContain("\\", result);
        Assert.DoesNotContain("..", result);
        Assert.DoesNotContain("?", result);
        Assert.DoesNotContain("*", result);
        Assert.EndsWith(".pdf", result);
    }

    [Fact]
    public void SanitizeFilename_HandlesBackslashesBlankAndMime()
    {
        Assert.Equal("doc.pdf", AttachmentPolicy.SanitizeFilename("..\\secret\\doc.pdf", null, MessageKind.File));
        Assert.Equal("allegato.png", AttachmentPolicy.SanitizeFilename("   ", "image/png", MessageKind.Image));
        Assert.Equal("fattura.pdf", AttachmentPolicy.SanitizeFilename("fattura", "application/pdf", MessageKind.File));
        Assert.Equal("_CON.pdf", AttachmentPolicy.SanitizeFilename("CON.pdf", "application/pdf", MessageKind.File));
        Assert.Equal("_nul.txt", AttachmentPolicy.SanitizeFilename("nul.txt", "text/plain", MessageKind.File));
    }

    [Fact]
    public void SanitizeFilename_TruncatesLongNamesPreservingExtension()
    {
        var longName = new string('a', 220) + ".mp4";
        var result = AttachmentPolicy.SanitizeFilename(longName, "video/mp4", MessageKind.Video);
        Assert.True(result.Length <= 120);
        Assert.EndsWith(".mp4", result);
    }

    [Fact]
    public void ResolveUniquePath_DeduplicatesExistingFiles()
    {
        var dir = Path.Combine(Path.GetTempPath(), $"confluo-dl-{Guid.NewGuid():N}");
        Directory.CreateDirectory(dir);
        try
        {
            var first = AttachmentPolicy.ResolveUniquePath(dir, "report.pdf");
            Assert.Equal("report.pdf", Path.GetFileName(first));
            File.WriteAllText(first, "test");

            var second = AttachmentPolicy.ResolveUniquePath(dir, "report.pdf");
            Assert.Equal("report (1).pdf", Path.GetFileName(second));
        }
        finally
        {
            Directory.Delete(dir, recursive: true);
        }
    }
}
