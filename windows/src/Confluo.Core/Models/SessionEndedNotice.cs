namespace Confluo.Core.Models;

public sealed record SessionEndedNotice(string Message, string? HomeserverUrl, string? UserId);
