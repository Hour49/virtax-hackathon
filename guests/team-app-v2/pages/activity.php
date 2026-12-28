<?php
declare(strict_types=1);
$requireLibrary('feed');

$handler = static function (Workspace $space): string
{
    only_links();
    $activity = $space->api->items('activity.list');
    page_heading('Activity', '', 'What happened in your teams, the newest first.');
    if (!$activity) { empty_state('Nothing yet', 'Moved tasks and comments show up here.'); }
    activity_feed($activity, array_column($space->api->items('tasks.list'), 'title', 'id'), $space);
    return 'Activity';
};
return ['menu' => 'Activity', 'roles' => ['admin', 'member', 'guest'], 'order' => 40, 'handler' => $handler];
