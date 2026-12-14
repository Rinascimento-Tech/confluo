using System.Text.Json;

namespace Confluo.Core.Models;

public static class EmailLoginHelper
{
    public static readonly int[] SmtpPorts = { 465, 587 };

    public static bool IsPlausibleEmailAddress(string? address)
    {
        var trimmed = address?.Trim() ?? string.Empty;
        if (string.IsNullOrEmpty(trimmed) || trimmed.Any(char.IsWhiteSpace))
        {
            return false;
        }

        var parts = trimmed.Split('@');
        if (parts.Length != 2)
        {
            return false;
        }

        var local = parts[0];
        var domain = parts[1];
        return !string.IsNullOrEmpty(local)
            && domain.Contains('.')
            && !domain.StartsWith('.')
            && !domain.EndsWith('.');
    }

    public static bool IsInputValid(string? email, string? password) =>
        IsPlausibleEmailAddress(email) && !string.IsNullOrWhiteSpace(password);

    public static string BuildLoginCommand(
        string email,
        string password,
        string? imapHost = null,
        string? smtpHost = null,
        int? smtpPort = null)
    {
        var payload = new Dictionary<string, object>
        {
            ["email"] = email.Trim(),
            ["password"] = password,
        };

        if (!string.IsNullOrWhiteSpace(imapHost))
        {
            payload["imap_host"] = imapHost.Trim();
        }

        if (!string.IsNullOrWhiteSpace(smtpHost))
        {
            payload["smtp_host"] = smtpHost.Trim();
        }

        if (smtpPort.HasValue)
        {
            payload["smtp_port"] = smtpPort.Value;
        }

        return "login " + JsonSerializer.Serialize(payload);
    }

    public static string? ErrorMessage(string? botMessage)
    {
        if (string.IsNullOrEmpty(botMessage))
        {
            return null;
        }

        var trimmed = botMessage.TrimStart();
        const string prefix = "login email fallito";
        if (!trimmed.StartsWith(prefix, StringComparison.OrdinalIgnoreCase))
        {
            return null;
        }

        if (trimmed.Length > prefix.Length && char.IsLetterOrDigit(trimmed[prefix.Length]))
        {
            return null;
        }

        return botMessage;
    }
}
