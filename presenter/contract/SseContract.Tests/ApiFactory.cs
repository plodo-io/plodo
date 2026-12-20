using Microsoft.Extensions.DependencyInjection;
using Microsoft.AspNetCore.Hosting;
using Microsoft.AspNetCore.Mvc.Testing;
using Microsoft.AspNetCore.TestHost;
using plodo.Backend.Repositories;

namespace SseContract.Tests;

/// <summary>Boots the real API in memory; the session repository is the in-memory one, nothing talks to Cassandra.</summary>
public sealed class ApiFactory : WebApplicationFactory<Program>
{
    public InMemorySessionRepository Repository { get; } = new();

    static ApiFactory()
    {
        // Program.cs reads these while it builds, before any factory hook runs: environment variables are the safe route.
        Environment.SetEnvironmentVariable("Jwt__SigningSecret",
            Convert.ToBase64String("sse-contract-tests-dummy-signing-secret-0123456789"u8.ToArray()));
        Environment.SetEnvironmentVariable("Jwt__ExpiryDuration", "60");
    }

    protected override void ConfigureWebHost(IWebHostBuilder builder)
    {
        builder.UseEnvironment("Development");
        builder.ConfigureTestServices(s => s.AddSingleton<ISessionRepository>(Repository));
    }
}
