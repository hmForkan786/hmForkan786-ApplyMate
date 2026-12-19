<?php

namespace Tests;

use Illuminate\Foundation\Testing\TestCase as BaseTestCase;

abstract class TestCase extends BaseTestCase
{
    protected function setUp(): void
    {
        parent::setUp();

        // Tests must never depend on a developer machine's environment: live
        // model-catalog access stays off unless a test explicitly enables it.
        config(['ai_safety.catalog.live_enabled' => false]);
    }
}
