using System.Net;
using System.Net.Http.Headers;
using System.Net.Http.Json;
using System.Text.Json;

namespace SseContract.Tests;

/// <summary>
/// Pins what swagger does not describe: the event stream at /session-stream (plan, line 807).
/// Observed on the code in api/ at the time of writing; a failing test is a change of the server's behaviour.
/// </summary>
public sealed class SseContractTests : IClassFixture<ApiFactory>
{
    private static readonly TimeSpan Wait = TimeSpan.FromSeconds(10);
    private readonly ApiFactory _factory;

    public SseContractTests(ApiFactory factory) => _factory = factory;

    private sealed record Joined(string SessionId, string Token, string UserId);

    private static string Token(JsonElement root) => root.GetProperty("accessToken").GetProperty("token").GetString()!;

    private async Task<(string SessionId, string HostToken)> CreateSession(HttpClient c)
    {
        var r = await c.PostAsJsonAsync("/v1/sessions", new { votingOptions = new[] { "👍", "❤️" } });
        Assert.True(r.StatusCode == HttpStatusCode.OK, await r.Content.ReadAsStringAsync());
        var j = await r.Content.ReadFromJsonAsync<JsonElement>();
        return (j.GetProperty("sessionId").GetString()!, Token(j));
    }

    private static async Task<string> JoinAudience(HttpClient c, string sessionId)
    {
        var r = await c.PostAsync($"/v1/sessions/{sessionId}/audience", null);
        Assert.Equal(HttpStatusCode.OK, r.StatusCode);
        return Token(await r.Content.ReadFromJsonAsync<JsonElement>());
    }

    private static Task<HttpResponseMessage> OpenStream(HttpClient c, string? headerToken, string? queryToken = null)
    {
        var url = queryToken is null ? "/session-stream" : $"/session-stream?access_token={queryToken}";
        var req = new HttpRequestMessage(HttpMethod.Get, url);
        req.Headers.Accept.Add(new MediaTypeWithQualityHeaderValue("text/event-stream"));
        if (headerToken != null) req.Headers.Authorization = new AuthenticationHeaderValue("Bearer", headerToken);
        return c.SendAsync(req, HttpCompletionOption.ResponseHeadersRead);
    }

    /// <summary>Reads lines until one equals <paramref name="expected"/>; returns all lines read.</summary>
    private static async Task<List<string>> ReadUntil(StreamReader reader, string expected)
    {
        var lines = new List<string>();
        using var cts = new CancellationTokenSource(Wait);
        while (true)
        {
            var line = await reader.ReadLineAsync(cts.Token) ?? throw new EndOfStreamException(string.Join("|", lines));
            lines.Add(line);
            if (line == expected) return lines;
        }
    }

    [Fact]
    public async Task Header_auth_gives_200_event_stream()
    {
        var c = _factory.CreateClient();
        var (_, host) = await CreateSession(c);
        using var resp = await OpenStream(c, host);
        Assert.Equal(HttpStatusCode.OK, resp.StatusCode);
        Assert.Equal("text/event-stream", resp.Content.Headers.ContentType?.MediaType);
    }

    [Fact]
    public async Task Query_string_auth_only_gives_the_observed_status()
    {
        // KNOWN FINDING: ConfigureAuthenticationExtension reads Request.PathBase (always empty here) instead of Request.Path,
        // so ?access_token= is never taken from the query string, and the stream answers 401.
        var c = _factory.CreateClient();
        var (_, host) = await CreateSession(c);
        using var resp = await OpenStream(c, null, host);
        Assert.Equal(HttpStatusCode.Unauthorized, resp.StatusCode);
    }

    [Fact]
    public async Task No_token_gives_401()
    {
        var c = _factory.CreateClient();
        using var resp = await OpenStream(c, null);
        Assert.Equal(HttpStatusCode.Unauthorized, resp.StatusCode);
    }

    [Fact]
    public async Task Vote_produces_event_vote_with_the_emoji()
    {
        var c = _factory.CreateClient();
        var (sid, host) = await CreateSession(c);
        var audience = await JoinAudience(c, sid);
        using var resp = await OpenStream(c, host);
        using var reader = new StreamReader(await resp.Content.ReadAsStreamAsync());

        var vote = new HttpRequestMessage(HttpMethod.Post, $"/v1/sessions/{sid}/votes") { Content = JsonContent.Create(new { vote = "👍" }) };
        vote.Headers.Authorization = new AuthenticationHeaderValue("Bearer", audience);
        var vr = await c.SendAsync(vote);
        Assert.Equal(HttpStatusCode.OK, vr.StatusCode);

        var lines = await ReadUntil(reader, "data: 👍");
        Assert.Contains("event: vote", lines);
    }

    [Fact]
    public async Task Delete_sends_event_terminate_before_its_200()
    {
        var c = _factory.CreateClient();
        var (sid, host) = await CreateSession(c);
        using var resp = await OpenStream(c, host);
        using var reader = new StreamReader(await resp.Content.ReadAsStreamAsync());

        // Hold the repository's delete back: the DELETE response cannot be sent while the gate is closed.
        var gate = new TaskCompletionSource();
        _factory.Repository.DestroyGate = gate.Task;
        try
        {
            var del = new HttpRequestMessage(HttpMethod.Delete, $"/v1/sessions/{sid}");
            del.Headers.Authorization = new AuthenticationHeaderValue("Bearer", host);
            var delTask = c.SendAsync(del);

            var lines = await ReadUntil(reader, "event: terminate");
            Assert.Contains("event: terminate", lines);
            Assert.False(delTask.IsCompleted, "the 200 must not arrive before the terminate event");

            gate.SetResult();
            Assert.Equal(HttpStatusCode.OK, (await delTask.WaitAsync(Wait)).StatusCode);
        }
        finally
        {
            _factory.Repository.DestroyGate = null;
            gate.TrySetResult();
        }
    }
}
