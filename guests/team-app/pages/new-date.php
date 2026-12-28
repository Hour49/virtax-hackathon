<?php
declare(strict_types=1);
$requireLibrary('calendar');

$handler = static function (Workspace $space): string
{
    $teams = array_column($space->working_teams(), 'name', 'id');
    $kinds = ['meeting' => date_kind('meeting'), 'release' => date_kind('release'), 'holiday' => date_kind('holiday'), 'other' => date_kind('other')];
    $errors = [];
    if ($_SERVER['REQUEST_METHOD'] === 'POST') {
        check_text($errors, 'title', 'Title', 200);
        check_choice($errors, 'team', 'Team', $teams);
        check_choice($errors, 'kind', 'Kind', $kinds);
        if (!valid_day(posted('day'))) { $errors['day'] = 'Enter a real day.'; }
        $body = ['team' => posted('team'), 'title' => posted('title'), 'day' => posted('day'), 'kind' => posted('kind')];
        save_or_error(fn(): array => $space->api->save('dates.create', $body), '/calendar?month=' . substr(posted('day'), 0, 7), $errors);
    }
    errors($errors);
    page_heading('New date', 'Calendar');
    ?>
    <div class="panel narrow">
        <?php form_start('/new-date'); ?>
            <?php field('title', 'Title', $errors); ?>
            <div class="field-pair">
                <?php field('day', 'Day', $errors, 'date'); ?>
                <?php choices('kind', 'Kind', $kinds, $errors, posted('kind') ?: 'meeting'); ?>
                <?php choices('team', 'Team', $teams, $errors, posted('team')); ?>
            </div>
            <button type="submit">Add date</button>
        </form>
    </div>
    <?php
    return 'New date';
};
return ['menu' => null, 'roles' => ['admin', 'member'], 'order' => 31, 'handler' => $handler];
