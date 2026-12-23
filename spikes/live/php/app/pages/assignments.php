<?php
return ['title' => 'Assignments', 'body' => function (): string {
    $rows = [];
    foreach (data('/v1/assignments') as $one) {
        $rows['assignment-' . $one['id']] = [$one['title'], $one['due'], $one['text'], count($one['missing'])];
    }
    return table('All assignments', ['Title', 'Deadline', 'Task', 'Missing'], $rows);
}];
