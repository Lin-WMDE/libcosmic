use derive_setters::Setters;

use super::rows::{Plan, Windowed};
use crate::widget::table::model::category::{ItemCategory, ItemInterface};
use crate::widget::table::model::selection::Selectable;
use crate::widget::table::model::{Entity, Model};
use crate::widget::{self, container, divider, menu};
use crate::{Apply, Element, theme};
use iced::{Alignment, Length, Padding, Size};

// THIS IS A PLACEHOLDER UNTIL A MORE SOPHISTICATED WIDGET CAN BE DEVELOPED

#[derive(Setters)]
#[must_use]
pub struct TableView<'a, SelectionMode, Item, Category, Message>
where
    Category: ItemCategory,
    Item: ItemInterface<Category>,
    Model<SelectionMode, Item, Category>: Selectable,
    SelectionMode: Default,
    Message: Clone + 'static,
{
    pub(super) model: &'a Model<SelectionMode, Item, Category>,

    #[setters(into)]
    pub(super) element_padding: Padding,
    #[setters(into)]
    pub(super) width: Length,
    #[setters(into)]
    pub(super) height: Length,

    #[setters(into)]
    pub(super) item_padding: Padding,
    pub(super) item_spacing: u16,
    pub(super) icon_spacing: u16,
    pub(super) icon_size: u16,

    #[setters(into)]
    pub(super) divider_padding: Padding,
    /// WMDE: height of the header row. `None` keeps it as tall as its text; a file list
    /// sets the 28 px header of the file manager.
    #[setters(strip_option, into)]
    pub(super) header_height: Option<Length>,

    // === Item Interaction ===
    #[setters(skip)]
    pub(super) on_item_mb_left: Option<Box<dyn Fn(Entity) -> Message + 'static>>,
    /// WMDE: the left button let go over a row, for a list that drags its selection: a press
    /// on a selected row keeps the selection for the drag, the release without one narrows it.
    #[setters(skip)]
    pub(super) on_item_mb_left_release: Option<Box<dyn Fn(Entity) -> Message + 'static>>,
    /// WMDE: wraps a finished row in something of the host's - a drop target, say.
    #[setters(skip)]
    pub(super) item_wrap:
        Option<Box<dyn Fn(Entity, Element<'a, Message>) -> Element<'a, Message> + 'a>>,
    #[setters(skip)]
    pub(super) on_item_mb_double: Option<Box<dyn Fn(Entity) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) on_item_mb_mid: Option<Box<dyn Fn(Entity) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) on_item_mb_right: Option<Box<dyn Fn(Entity) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) item_context_builder: Box<dyn Fn(&Item) -> Option<Vec<menu::Tree<Message>>>>,
    // Item DND

    // === Category Interaction ===
    #[setters(skip)]
    pub(super) on_category_mb_left: Option<Box<dyn Fn(Category) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) on_category_mb_double: Option<Box<dyn Fn(Category) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) on_category_mb_mid: Option<Box<dyn Fn(Category) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) on_category_mb_right: Option<Box<dyn Fn(Category) -> Message + 'static>>,
    #[setters(skip)]
    pub(super) category_context_builder: Box<dyn Fn(Category) -> Option<Vec<menu::Tree<Message>>>>,
}

impl<'a, SelectionMode, Item, Category, Message>
    From<TableView<'a, SelectionMode, Item, Category, Message>> for Element<'a, Message>
where
    Category: ItemCategory,
    Item: ItemInterface<Category>,
    Model<SelectionMode, Item, Category>: Selectable,
    SelectionMode: Default,
    Message: Clone + 'static,
{
    fn from(val: TableView<'a, SelectionMode, Item, Category, Message>) -> Self {
        // WMDE: only the rows near the screen are built; see `rows.rs`. The column is the
        // header, then a divider and a row per row.
        let size = Size::new(val.width, val.height);
        let rows = val.model.order.len();
        Windowed::new(size, rows, 1, 2, move |plan| val.column(plan)).into()
    }
}

impl<'a, SelectionMode, Item, Category, Message>
    TableView<'a, SelectionMode, Item, Category, Message>
where
    Category: ItemCategory,
    Item: ItemInterface<Category>,
    Model<SelectionMode, Item, Category>: Selectable,
    SelectionMode: Default,
    Message: Clone + 'static,
{
    /// The table's column with the rows of `plan` built and the others as spacers.
    fn column(&self, plan: Plan) -> Element<'a, Message> {
        // Header row
        let header_row = self
            .model
            .categories
            .iter()
            .copied()
            .map(|category| {
                let cat_context_tree = (self.category_context_builder)(category);

                let mut sort_state = 0;

                if let Some(sort) = self.model.sort
                    && sort.0 == category
                {
                    if sort.1 {
                        sort_state = 1;
                    } else {
                        sort_state = 2;
                    }
                };

                // Build the category header
                widget::row::with_capacity(2)
                    .spacing(self.icon_spacing)
                    .push(widget::text::heading(category.to_string()))
                    .push_maybe(match sort_state {
                        1 => Some(widget::icon::from_name("pan-up-symbolic").icon()),
                        2 => Some(widget::icon::from_name("pan-down-symbolic").icon()),
                        _ => None,
                    })
                    .apply(container)
                    .padding(
                        Padding::default()
                            .left(self.item_padding.left)
                            .right(self.item_padding.right),
                    )
                    .width(category.width())
                    .height(self.header_height.unwrap_or(Length::Shrink))
                    .align_x(category.align())
                    .align_y(Alignment::Center)
                    .apply(widget::mouse_area)
                    .apply(|mouse_area| {
                        if let Some(ref on_category_select) = self.on_category_mb_left {
                            mouse_area.on_press((on_category_select)(category))
                        } else {
                            mouse_area
                        }
                    })
                    .apply(|mouse_area| widget::context_menu(mouse_area, cat_context_tree))
                    .apply(Element::from)
            })
            .apply(widget::row::with_children)
            .apply(Element::from);
        // Square in the WMDE theme, where radius_xl is zero; a theme that rounds its list
        // rows rounds these too. Read once per view rather than per row.
        let row_radii = theme::active().cosmic().corner_radii.radius_xl;

        // Build the items
        let items_full = if self.model.items.is_empty() {
            vec![
                divider::horizontal::default()
                    .apply(container)
                    .padding(self.divider_padding)
                    .apply(Element::from),
            ]
        } else {
            self.model
                .iter()
                .skip(plan.first)
                .take(plan.last - plan.first)
                .flat_map(move |entity| {
                    let item = self.model.item(entity).unwrap();
                    let categories = &self.model.categories;
                    let selected = self.model.is_active(entity);
                    let item_context = (self.item_context_builder)(item);

                    [
                        divider::horizontal::default()
                            .apply(container)
                            .padding(self.divider_padding)
                            .apply(Element::from),
                        categories
                            .iter()
                            .map(|category| {
                                widget::row::with_capacity(2)
                                    .spacing(self.icon_spacing)
                                    .push_maybe(
                                        item.get_icon(*category)
                                            .map(|icon| icon.size(self.icon_size)),
                                    )
                                    .push(widget::text::body(item.get_text(*category)))
                                    .align_y(Alignment::Center)
                                    .apply(container)
                                    .width(category.width())
                                    .align_x(category.align())
                                    .align_y(Alignment::Center)
                                    .apply(Element::from)
                            })
                            .apply(widget::row::with_children)
                            // WMDE: a cell without an icon is shorter than one with it; centred,
                            // its text stands on the same line as the text beside the icon.
                            .align_y(Alignment::Center)
                            // A row is a list row, so it is a `ListItem` button and not a
                            // painted container: that is what carries the pointer highlight,
                            // the pressed fill and the square corners the rest of the stack's
                            // lists use. Left click rides on the button; the other buttons
                            // stay on the mouse area around it, which has no styling of its
                            // own.
                            .apply(widget::button::custom)
                            .padding(self.item_padding)
                            .width(Length::Fill)
                            // No on_press: a button that takes the press consumes it, and the
                            // mouse area around it would never see the second click of a
                            // double click. force_enabled keeps the hover and selected
                            // styling that an on_press-less button would otherwise lose.
                            .force_enabled(true)
                            .selected(selected)
                            .class(theme::Button::ListItem(row_radii))
                            .apply(widget::mouse_area)
                            // Left click
                            .apply(|mouse_area| {
                                if let Some(ref on_item_mb) = self.on_item_mb_left {
                                    mouse_area.on_press((on_item_mb)(entity))
                                } else {
                                    mouse_area
                                }
                            })
                            .apply(|mouse_area| {
                                if let Some(ref on_item_mb) = self.on_item_mb_left_release {
                                    mouse_area.on_release((on_item_mb)(entity))
                                } else {
                                    mouse_area
                                }
                            })
                            // Double click
                            .apply(|mouse_area| {
                                if let Some(ref on_item_mb) = self.on_item_mb_double {
                                    mouse_area.on_double_click((on_item_mb)(entity))
                                } else {
                                    mouse_area
                                }
                            })
                            // Middle click
                            .apply(|mouse_area| {
                                if let Some(ref on_item_mb) = self.on_item_mb_mid {
                                    mouse_area.on_middle_press((on_item_mb)(entity))
                                } else {
                                    mouse_area
                                }
                            })
                            // Right click
                            .apply(|mouse_area| {
                                if let Some(ref on_item_mb) = self.on_item_mb_right {
                                    mouse_area.on_right_press((on_item_mb)(entity))
                                } else {
                                    mouse_area
                                }
                            })
                            // WMDE: the open menu stays with the row it was opened over when the
                            // model is rebuilt in another order: menu state follows position.
                            .apply(|mouse_area| {
                                widget::context_menu(mouse_area, item_context)
                                    .keep_items_while_open(true)
                            })
                            .apply(Element::from)
                            .apply(|row| match self.item_wrap {
                                Some(ref wrap) => wrap(entity, row),
                                None => row,
                            }),
                    ]
                })
                .collect::<Vec<Element<'a, Message>>>()
        };
        let spacing = f32::from(self.item_spacing);
        let mut elements = Vec::with_capacity(items_full.len() + 3);
        elements.push(header_row);
        elements.extend(plan.spacer(plan.first, spacing));
        elements.extend(items_full);
        elements.extend(plan.spacer(plan.rows - plan.last, spacing));
        elements
            .apply(widget::column::with_children)
            .width(self.width)
            .height(self.height)
            .spacing(self.item_spacing)
            .padding(self.element_padding)
            .apply(Element::from)
    }
}

impl<'a, SelectionMode, Item, Category, Message>
    TableView<'a, SelectionMode, Item, Category, Message>
where
    SelectionMode: Default,
    Model<SelectionMode, Item, Category>: Selectable,
    Category: ItemCategory,
    Item: ItemInterface<Category>,
    Message: Clone + 'static,
{
    pub fn new(model: &'a Model<SelectionMode, Item, Category>) -> Self {
        let cosmic_theme::Spacing {
            space_xxxs,
            space_xxs,
            ..
        } = theme::spacing();

        Self {
            model,

            element_padding: Padding::from(0),
            width: Length::Fill,
            height: Length::Shrink,

            item_padding: Padding::from(space_xxs),
            item_spacing: 0,
            icon_spacing: space_xxxs,
            icon_size: 24,

            divider_padding: Padding::from(0).left(space_xxxs).right(space_xxxs),
            header_height: None,

            on_item_mb_left: None,
            on_item_mb_left_release: None,
            item_wrap: None,
            on_item_mb_double: None,
            on_item_mb_mid: None,
            on_item_mb_right: None,
            item_context_builder: Box::new(|_| None),

            on_category_mb_left: None,
            on_category_mb_double: None,
            on_category_mb_mid: None,
            on_category_mb_right: None,
            category_context_builder: Box::new(|_| None),
        }
    }

    pub fn on_item_left_click<F>(mut self, on_click: F) -> Self
    where
        F: Fn(Entity) -> Message + 'static,
    {
        self.on_item_mb_left = Some(Box::new(on_click));
        self
    }

    /// WMDE: the left button let go over a row.
    pub fn on_item_left_release<F>(mut self, on_release: F) -> Self
    where
        F: Fn(Entity) -> Message + 'static,
    {
        self.on_item_mb_left_release = Some(Box::new(on_release));
        self
    }

    /// WMDE: wraps each finished row through `wrap`, which gets the row's entity.
    pub fn item_wrap<F>(mut self, wrap: F) -> Self
    where
        F: Fn(Entity, Element<'a, Message>) -> Element<'a, Message> + 'a,
    {
        self.item_wrap = Some(Box::new(wrap));
        self
    }

    pub fn on_item_double_click<F>(mut self, on_click: F) -> Self
    where
        F: Fn(Entity) -> Message + 'static,
    {
        self.on_item_mb_double = Some(Box::new(on_click));
        self
    }

    pub fn on_item_middle_click<F>(mut self, on_click: F) -> Self
    where
        F: Fn(Entity) -> Message + 'static,
    {
        self.on_item_mb_mid = Some(Box::new(on_click));
        self
    }

    pub fn on_item_right_click<F>(mut self, on_click: F) -> Self
    where
        F: Fn(Entity) -> Message + 'static,
    {
        self.on_item_mb_right = Some(Box::new(on_click));
        self
    }

    pub fn item_context<F>(mut self, context_menu_builder: F) -> Self
    where
        F: Fn(&Item) -> Option<Vec<menu::Tree<Message>>> + 'static,
        Message: 'static,
    {
        self.item_context_builder = Box::new(context_menu_builder);
        self
    }

    pub fn on_category_left_click<F>(mut self, on_select: F) -> Self
    where
        F: Fn(Category) -> Message + 'static,
    {
        self.on_category_mb_left = Some(Box::new(on_select));
        self
    }
    pub fn on_category_double_click<F>(mut self, on_select: F) -> Self
    where
        F: Fn(Category) -> Message + 'static,
    {
        self.on_category_mb_double = Some(Box::new(on_select));
        self
    }
    pub fn on_category_middle_click<F>(mut self, on_select: F) -> Self
    where
        F: Fn(Category) -> Message + 'static,
    {
        self.on_category_mb_mid = Some(Box::new(on_select));
        self
    }

    pub fn on_category_right_click<F>(mut self, on_select: F) -> Self
    where
        F: Fn(Category) -> Message + 'static,
    {
        self.on_category_mb_right = Some(Box::new(on_select));
        self
    }

    pub fn category_context<F>(mut self, context_menu_builder: F) -> Self
    where
        F: Fn(Category) -> Option<Vec<menu::Tree<Message>>> + 'static,
        Message: 'static,
    {
        self.category_context_builder = Box::new(context_menu_builder);
        self
    }
}
