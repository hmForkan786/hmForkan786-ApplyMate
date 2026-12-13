<?php

namespace App\Http\Controllers\Api\V1;

use App\Http\Controllers\Controller;
use App\Models\Application;
use App\Models\EmailAccountConnection;
use App\Models\EmailMessage;
use App\Services\Email\EmailFollowUpService;
use App\Services\Email\EmailSyncService;
use App\Services\Email\GmailOAuthService;
use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Validation\Rule;
use RuntimeException;

/**
 * User-owned, read-only Gmail monitoring endpoints.
 *
 * Every response intentionally omits OAuth tokens. No endpoint can send,
 * delete, archive or modify a mailbox message.
 */
class EmailMonitoringController extends Controller
{
    public function __construct(
        private GmailOAuthService $oauth,
        private EmailSyncService $sync,
        private EmailFollowUpService $followUp,
    ) {
    }

    public function status(Request $request): JsonResponse
    {
        $connection = $this->connection($request);

        return response()->json([
            'configured' => $this->oauth->isConfigured(),
            'connection' => $connection ? $this->connectionSummary($connection) : null,
            'sync' => $connection?->syncState,
        ]);
    }

    public function authorize(Request $request): JsonResponse
    {
        return response()->json(['url' => $this->oauth->authorizationUrl($request->user())]);
    }

    public function callback(Request $request): JsonResponse
    {
        $data = $request->validate([
            'code' => ['required', 'string', 'max:2048'],
            'state' => ['required', 'string', 'max:512'],
        ]);

        try {
            $connection = $this->oauth->handleCallback($request->user(), $data['code'], $data['state']);
        } catch (RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        return response()->json(['connection' => $this->connectionSummary($connection)], 201);
    }

    public function disconnect(Request $request, int $connection): JsonResponse
    {
        $model = $this->findConnection($request, $connection);
        if (! $model) {
            abort(404);
        }
        $this->oauth->disconnect($model);

        return response()->json(['connection' => $this->connectionSummary($model->fresh())]);
    }

    public function sync(Request $request, int $connection): JsonResponse
    {
        $model = $this->findConnection($request, $connection);
        if (! $model) {
            abort(404);
        }

        return response()->json($this->sync->sync($model));
    }

    public function messages(Request $request): JsonResponse
    {
        $query = EmailMessage::where('user_id', $request->user()->id)
            ->with(['application:id,status,job_listing_id'])
            ->orderByDesc('received_at')
            ->orderByDesc('id');

        if ($category = $request->string('category')->toString()) {
            $query->where(function ($q) use ($category) {
                $q->where('category', $category)->orWhere('user_category', $category);
            });
        }
        if ($applicationId = $request->integer('application_id')) {
            $query->where('application_id', $applicationId);
        }
        if ($request->boolean('unassociated_only')) {
            $query->whereNull('application_id');
        }

        return response()->json([
            'messages' => $query->limit(100)->get(),
        ]);
    }

    public function message(Request $request, int $message): JsonResponse
    {
        $model = EmailMessage::where('id', $message)
            ->where('user_id', $request->user()->id)
            ->firstOrFail();

        return response()->json(['message' => $model->load('application')]);
    }

    public function correct(Request $request, int $message): JsonResponse
    {
        $model = EmailMessage::where('id', $message)
            ->where('user_id', $request->user()->id)
            ->firstOrFail();

        $data = $request->validate([
            'category' => ['required', 'string', Rule::in(EmailMessage::CATEGORIES)],
        ]);
        $model->update([
            'user_category' => $data['category'],
            'user_corrected' => true,
        ]);

        return response()->json(['message' => $model->fresh()]);
    }

    public function associate(Request $request, int $message): JsonResponse
    {
        $model = EmailMessage::where('id', $message)
            ->where('user_id', $request->user()->id)
            ->firstOrFail();

        $data = $request->validate([
            'application_id' => ['required', 'integer', 'exists:applications,id'],
        ]);
        $application = Application::where('id', $data['application_id'])
            ->where('user_id', $request->user()->id)
            ->firstOrFail();
        $model->update(['application_id' => $application->id]);

        return response()->json(['message' => $model->fresh()]);
    }

    public function followUp(Request $request, int $message): JsonResponse
    {
        $model = EmailMessage::where('id', $message)
            ->where('user_id', $request->user()->id)
            ->firstOrFail();

        if ($model->application_id === null) {
            return response()->json(['message' => 'Associate this message with an application first.'], 422);
        }
        $application = Application::where('id', $model->application_id)
            ->where('user_id', $request->user()->id)
            ->firstOrFail();

        try {
            $draft = $this->followUp->generate($request->user(), $application, $model);
        } catch (RuntimeException $e) {
            return response()->json(['message' => $e->getMessage()], 422);
        }

        return response()->json(['draft' => $draft], 201);
    }

    private function connection(Request $request): ?EmailAccountConnection
    {
        return EmailAccountConnection::where('user_id', $request->user()->id)
            ->where('provider', 'gmail')
            ->first();
    }

    private function findConnection(Request $request, int $id): ?EmailAccountConnection
    {
        return EmailAccountConnection::where('id', $id)
            ->where('user_id', $request->user()->id)
            ->first();
    }

    /**
     * @return array<string,mixed>
     */
    private function connectionSummary(EmailAccountConnection $connection): array
    {
        return [
            'id' => $connection->id,
            'provider' => $connection->provider,
            'email_address' => $connection->email_address,
            'status' => $connection->status,
            'scope' => $connection->scope,
            'token_expires_at' => $connection->token_expires_at?->toIso8601String(),
            'last_synced_at' => $connection->last_synced_at?->toIso8601String(),
            'last_error' => $connection->last_error,
            'disconnected_at' => $connection->disconnected_at?->toIso8601String(),
        ];
    }
}
