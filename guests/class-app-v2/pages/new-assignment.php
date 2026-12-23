<?php
declare(strict_types=1);

function new_assignment_page(DataApi $api, array $me): string
{
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        foreach (['title' => ['Title', 512], 'instructions' => ['Instructions', 16384]] as $key => [$label, $max]) {
            check_text($errors, $key, $label, $max);
        }
        if (!in_array(posted('class'), array_column($me['classes'], 'id'), true)) { $errors['class'] = 'Choose one of your classes.'; }
        $input = posted('due_at');
        $dueAt = preg_match('/\A\d{4}-\d{2}-\d{2}T\d{2}:\d{2}\z/', $input) ? $input . ':00Z' : $input;
        if (!valid_timestamp($dueAt) || $dueAt <= $me['now']) {
            $errors['due_at'] = 'Enter a due date and time after ' . when($me['now']) . '.';
        }
        $body = ['class' => posted('class'), 'title' => posted('title'), 'instructions' => posted('instructions'), 'due_at' => $dueAt];
        save_or_error(fn() => $api->setAssignment($body), '/assignments', $errors);
    }
    errors($errors);
    ?>
    <p class="eyebrow">FOR YOUR CLASS</p>
    <h1>New assignment</h1>
    <p class="lead">Give your pupils a clear place to start.</p>
    <div class="panel form-panel">
        <?php form_start('/new-assignment'); ?>
            <?php choices('class', 'Class', array_column($me['classes'], 'name', 'id'), $errors); ?>
            <?php field('title', 'Title', $errors); ?>
            <?php field('instructions', 'Instructions', $errors, 'textarea', 16384); ?>
            <?php field('due_at', 'Due date and time', $errors, 'datetime-local', 20, 'Use UTC. School time: ' . when($me['now']) . '.'); ?>
            <button type="submit">Set assignment</button>
        </form>
    </div>
    <?php
    return 'New assignment';
}
return ['menu' => 'New assignment', 'roles' => ['teacher'], 'order' => 30, 'handler' => 'new_assignment_page'];
