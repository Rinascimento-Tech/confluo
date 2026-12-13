using System.Net;

namespace Confluo.Core.Matrix;

public sealed class MatrixApiException : HttpRequestException
{
    public MatrixApiException(string message, HttpStatusCode statusCode, string? errorCode, bool isSoftLogout)
        : base(message, null, statusCode)
    {
        ErrorCode = errorCode;
        IsSoftLogout = isSoftLogout;
    }

    public string? ErrorCode { get; }

    public bool IsSoftLogout { get; }

    public bool IsSessionInvalid => StatusCode == HttpStatusCode.Unauthorized;
}
