<?php

namespace App\Enums\Inventory;

enum DriftReportStatus: string
{
    case Passed = 'passed';
    case Failed = 'failed';
}
