# The product view

This file has the notes of one area of the project. The product view (P16): the drawn product, other designs on it, the sides, the photos and the turntable. The rules for all work and the index of all the notes are in `CLAUDE.md` (ADR 0237).

## Product view

- The drawn product has a realistic look (ADR 0101): `emb_render::product` lights a height field (round edges by kind, `ProductPart::Fold`, seam grooves) with the user's `Lighting`, adds the fabric of the kind (`product::weave`) and a soft shadow of the embroidery in the saved picture; the app keeps the `product::Shading` of a kind and a light, so a color change only paints again.
- A new product kind needs a roundness, a fabric and folds; a seam (a line of 3 mm or less) stops at the edge of the product.
- Other designs on the product (ADR 0102) are `ProductView::extras` (`ProductExtra`: a copy of the design, its place and a key from its contents); the app stitches each one once by its key (`product::Extras`) and draws it as a picture over the product.
- A side of a garment is a kind of its own (ADR 0103: `ProductKind::turned`, `side`, `on`); `ProductView::kind` is the side that shows, the open design is on it, each extra has a `side`, and `both_sides` puts both sides in the saved picture; the list to choose from is `ProductKind::PRODUCTS`.
- The approval sheet has a product page (ADR 0104: `sheet::product_page`, pictures from `product::pictures_of_design`, `OutputProfile::approval_product`); a picture on a page is `page::Op::Image` (a JPEG image in the PDF), so a new page drawer needs it.
- A new product kind (ADR 0105) needs a drawing, placements inside its outline, a roundness, a fabric and `kiosk::fabric_of`; `ProductKind::warp` curves a design on a cap in the pictures.
- Two-tone products (ADR 0106): a trim part is an area with `Shade::Trim` (a group of `ProductKind::trims`, the same names on both sides); it shows only with `ProductView::trim` (`part_color`), and the drawing cuts it at the edge of the product; the garment colors are `product::SWATCHES`.
- Photos of the user's products (ADR 0107): `ProductPicture::mask` (`PhotoMask`, runs of cells) and `placements` (`PhotoPlacement`); `emb_render::photo` picks, paints and recolors; the window is `product_photo.rs`, and the templates are `.embproduct` files in the `products` folder (`product::template_to_string`).
- The turntable (ADR 0108) is `emb_render::turntable::Body` (a body blown up from the front and back outlines, `product::turn_side` pictures on it; a new product kind needs a `depth` and, if its bottom is closed, `open_bottom`); the app job and window are `turntable.rs`.
- Garment sizes and measures (ADR 0302) are `emb_model::garment_size`: `ProductView::size` scales the drawing, so take placements, the box and the outline from the `ProductView` (`placements`, `drawn_bbox`), not from the `ProductKind`.
