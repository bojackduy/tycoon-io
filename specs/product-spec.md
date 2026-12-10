# Cờ tỷ phú Việt Nam — Đặc tả sản phẩm

**Trạng thái:** Bản nháp để duyệt phạm vi.  
**Phạm vi đề xuất:** Web 2D, bàn cờ Việt hóa, 2–6 người chơi trực tuyến trong phòng riêng. Góc nhìn 3D xoay tự do là phần mở rộng.

## 1. Trải nghiệm muốn tạo ra

Một nhóm bạn có thể mở link, vào cùng phòng và chơi trọn ván cờ tỷ phú trên điện thoại hoặc máy tính. Ba khoảnh khắc phải làm tốt: **tự cầm quân đi theo số xúc xắc**, **thấy đất của mình phát triển qua từng cấp**, và **cùng ra giá khi một ô được đấu giá**. Người mới luôn biết đang tới lượt ai, còn bao nhiêu bước và vì sao mình phải trả tiền.

## 2. Bàn cờ mang chất Việt Nam

- **Giao diện và nội dung tiếng Việt:** Xuất phát, Cơ hội, Khí vận, Vào tù, Đỗ xe miễn phí, Tiền thuê, Chủ quyền, Thế chấp. Dùng tiền trong game hiển thị dạng `100.000 ₫`; không quy đổi sang tiền thật. Giá trên bàn là giá trong game, không mô phỏng thị trường bất động sản.
- **40 ô:** 22 ô đất thuộc tám nhóm màu, bốn ga, hai tiện ích, ba ô Cơ hội, ba ô Khí vận, hai ô thuế và bốn ô góc. Hai bộ bài, mỗi bộ 16 thẻ, dùng tình huống Việt hóa nhưng giữ hiệu ứng luật đã chọn. Ví dụ: hoàn thuế, nhận lì xì, sửa đường phố, đi đến ga gần nhất.
- **Địa danh làm nên bản sắc:** Ví dụ nhóm Hà Nội có Hàng Đào, Tràng Tiền, Phan Đình Phùng; nhóm Huế có Lê Lợi, Nguyễn Huệ, Đường 23 Tháng 8; nhóm TP.HCM có Đồng Khởi, Nguyễn Huệ, Lê Lợi. Ghi tên thành phố trên thẻ chủ quyền để phân biệt đường trùng tên. Ga Hà Nội, Ga Huế, Ga Đà Nẵng và Ga Sài Gòn là các tên đề xuất cho nhóm ga.
- **Hình ảnh riêng:** Bản in giữa bàn lấy cảm hứng từ bản đồ Việt Nam; ô đất và thẻ lấy cảm hứng từ nhà ống, mái ngói, biển hiệu phố và kiến trúc địa phương. Màu nhóm luôn đi kèm tên hoặc ký hiệu.
- **Đọc dễ trên điện thoại:** Có chế độ vừa màn hình, phóng to và kéo bàn, cùng danh sách 40 ô để xem thẻ khi chữ trên bàn quá nhỏ. Chạm một ô mở thẻ có giá mua, chủ sở hữu, cấp hiện tại, tiền thuê từng cấp và tình trạng thế chấp.

## 3. Luật và thao tác trong ván

### 3.1 Tung xúc xắc rồi tự di chuyển

1. Mỗi người tung hai xúc xắc để chọn người đi đầu; đồng điểm cao nhất thì những người hòa tung lại. Trong mỗi lượt, chỉ người đang chơi mới được tung để di chuyển.
2. Sau khi tung, quân vẫn ở ô cũ. Bàn cờ tô sáng ô hợp lệ tiếp theo, hiện số bước còn lại và đánh dấu ô đích.
3. Người chơi giữ và kéo **quân của mình** theo đường đi hợp lệ, chạm ô kế tiếp hoặc bấm **Tiến 1 ô**. Có thể kéo qua nhiều ô liền kề nếu đi qua đúng thứ tự; thao tác thả sai hướng hoặc quá đích không tiêu bước và không dịch quân. Có nút **Đi hết số bước** cho người muốn chơi nhanh và thao tác bằng bàn phím.
4. Các ô đi ngang không kích hoạt mua, thuế, tiền thuê hay rút thẻ. Chỉ ô đích kích hoạt hiệu ứng một lần. Ngoại lệ: đi tới hoặc qua Xuất phát theo hướng tiến nhận lương đúng một lần khi chạm mốc đó. Thẻ ra lệnh lùi, di chuyển đến ô khác hoặc vào tù được thực hiện theo chỉ dẫn, độc lập với số bước xúc xắc.
5. Tung đôi được tung thêm sau khi xử lý ô đích; lần tung đôi thứ ba liên tiếp đi thẳng vào tù, không đi theo kết quả lần tung đó. Trong tù: trả phí, dùng thẻ miễn phí hoặc thử tung đôi. Tung đôi để thoát tù không cho lượt tung thêm; lần thử thứ ba thất bại thì phải trả phí rồi đi theo số vừa tung. Bãi đỗ xe miễn phí không thưởng tiền.

### 3.2 Mua đất, xây cao, tăng tiền thuê

| Cấp | Thứ người chơi thấy trên ô | Tiền thuê |
|---|---|---|
| 0 | Đất trống và dấu chủ sở hữu | Giá cơ bản; gấp đôi nếu cùng chủ sở hữu trọn nhóm màu |
| 1 | Nhà một tầng | Mức cấp 1 |
| 2 | Nhà hai tầng | Cao hơn cấp 1 |
| 3 | Nhà ba tầng | Cao hơn cấp 2 |
| 4 | Dãy nhà cao hơn, có thêm một tầng | Cao hơn cấp 3 |
| 5 | Khách sạn cao và nổi bật hơn cấp 4 | Cao nhất |

- **Hình ảnh tăng cấp:** Trong 2D, dùng hình chiếu nghiêng để nhìn thấy mặt đứng và tầng mới chồng lên; cấp 1–4 biểu diễn 1–4 nhà theo luật, không cần bốn mô hình rời trên một ô nhỏ. Giữ nhãn cấp và tiền thuê hiện tại dễ đọc. Khi bán công trình, nhà thấp xuống và giá thuê giảm ngay.
- **Điều kiện xây:** Có toàn bộ nhóm cùng màu, không còn ô thế chấp trong nhóm và đủ tiền. Xây và bán đều, chênh lệch tối đa một cấp trong nhóm. Phải có bốn nhà trên mỗi ô trong nhóm trước khi nâng ô đầu tiên thành khách sạn. Khách sạn trả lại bốn nhà của ô đó cho ngân hàng.
- **Nguồn cung:** 32 nhà, 12 khách sạn. Khi người chơi đủ điều kiện cùng tranh món cuối, đấu giá. Nếu bán khách sạn mà ngân hàng thiếu bốn nhà để đổi, cho bán toàn bộ công trình của nhóm theo giá thanh lý thay vì để ván mắc kẹt.
- **Giá minh bạch:** Trước khi xác nhận nâng cấp, xem phí xây, tiền mặt còn lại và mức thuê cũ → mới. Khi người khác đáp xuống, thu mức đang hiển thị. Ô thế chấp không thu tiền thuê; ga và tiện ích có công thức riêng và không được xây nhà.

### 3.3 Kinh tế và kết thúc ván

- **Mua hoặc đấu giá:** Đến ô vô chủ, mua theo giá niêm yết hoặc mở đấu giá, kể cả khi không đủ tiền mua ngay. Tất cả người chưa phá sản được tham gia, kể cả người vừa từ chối mua. Chỉ chấp nhận giá vượt mức hiện tại và nằm trong tiền mặt. Không ai trả giá thì ô vẫn thuộc ngân hàng.
- **Thu tiền và rút thẻ:** Tự thu tiền thuê, thuế và phí, ghi rõ người trả, người nhận và lý do trong nhật ký. Thẻ di chuyển có thể kích hoạt hiệu ứng ở ô mới. Thẻ ra tù được giữ ngoài bộ bài đến khi dùng hoặc trả lại.
- **Quản lý tài sản:** Bán công trình cho ngân hàng với nửa giá mua. Muốn thế chấp hoặc giao dịch đất thì nhóm của ô đó không còn công trình. Chuộc với giá thế chấp cộng 10%. Người nhận ô đang thế chấp chọn chuộc ngay hoặc trả lãi chuyển nhượng 10% để giữ thế chấp.
- **Giao dịch:** Đề nghị đổi tiền, giấy chủ quyền hoặc thẻ ra tù. Cả hai thấy đầy đủ điều khoản và phí trước khi đồng ý. Nếu quyền sở hữu hoặc số dư thay đổi làm đề nghị không còn hợp lệ, hủy đề nghị và không chuyển một phần tài sản.
- **Nợ và phá sản:** Tạm dừng lượt để người nợ huy động tiền hoặc xác nhận phá sản nếu không đủ. Nợ người chơi thì chuyển tài sản còn lại cho chủ nợ; nợ ngân hàng thì xóa thế chấp và đấu giá lại giấy chủ quyền. Người còn lại cuối cùng thắng; màn tổng kết hiển thị người thắng và thứ tự bị loại.

## 4. Multiplayer trực tuyến

| Tình huống | Hành vi mong muốn |
|---|---|
| Tạo và tham gia phòng | Chủ phòng tạo phòng riêng, sao chép link hoặc mã. Bạn bè vào bằng biệt danh, chọn quân không trùng và bấm sẵn sàng. Chủ phòng bắt đầu khi có 2–6 người đã sẵn sàng. Không cần tài khoản trong v1. |
| Đang chơi | Mọi máy thấy cùng người đang tới lượt, mặt xúc xắc, vị trí quân, chủ quyền, cấp nhà, số dư và nhật ký. Quyền tung/di chuyển chỉ thuộc người đang chơi. Đấu giá và phản hồi giao dịch mở đúng người đủ điều kiện. |
| Thao tác đồng thời | Phòng quyết định kết quả cuối cùng. Nếu hai giá đến đồng thời, chỉ một giá bằng nhau được nhận; người còn lại thấy giá mới và có thể đặt lại. Bấm hai lần, mất mạng rồi gửi lại, hoặc mở hai tab không được trừ tiền hay cộng bước hai lần. |
| Tải lại hoặc mất mạng | Giữ đúng ghế và khôi phục trạng thái phòng, bao gồm số bước còn lại, đấu giá hoặc khoản nợ đang xử lý. Người khác thấy trạng thái mất kết nối; không coi ngắt mạng ngắn là bỏ ván. |
| Rời ván hoặc vắng mặt | Đề xuất giữ ghế 3 phút khi mất kết nối. Nếu hết hạn và ván đang chờ người đó, chuyển ghế cho máy đánh thay tới hết ván; người quay lại có thể xem. Nếu họ chưa có quyết định phải xử lý, giữ trạng thái ván cho đến khi cần họ. Người chủ phòng mất kết nối không làm kết thúc ván; nếu đang ở sảnh, chuyển quyền chủ phòng sau thời gian giữ ghế. |

Máy đánh thay cần hoàn tất được các quyết định bắt buộc: tung, đi quân, mua hoặc mở đấu giá, xử lý thẻ, ra tù, trả nợ/phá sản và kết thúc lượt. Việc mở chế độ chơi riêng với máy hoặc chuyền máy có thể thực hiện sau; không thay thế kiểm thử multiplayer giữa hai thiết bị.

## 5. Ưu tiên giao hàng

| Mốc | Phạm vi |
|---|---|
| **V1 — Chơi trọn ván 2D** | Bàn Việt Nam 40 ô; luật, 32 thẻ và kinh tế ở trên; tự đi quân; tài sản 6 cấp hiển thị cao dần; phòng riêng, đồng bộ, vào lại, đánh thay khi mất kết nối; giao diện điện thoại và máy tính. |
| **Sau v1 — Bàn 3D xoay được** | Cùng bàn và luật, nhưng người chơi có thể kéo hoặc vuốt để xoay quanh bàn, phóng to/thu nhỏ và đặt lại camera. Công trình là mô hình có chiều cao thay đổi theo cấp. Tách cử chỉ xoay bàn khỏi kéo quân; đổi 2D/3D giữa lượt không thay đổi trạng thái. |
| **Ngoài phạm vi ban đầu** | Phòng công khai, xếp hạng, chat, vật phẩm trả phí, tiền thật và luật nhà tùy chỉnh. |

## 6. Tiêu chí nghiệm thu

1. Hai người trên hai thiết bị tham gia bằng cùng link và chơi từ sảnh đến khi có người thắng. Phòng hỗ trợ đủ sáu ghế và từ chối người thứ bảy. Mọi máy thấy cùng kết quả ván.
2. Tung `3 + 4`: quân chỉ đi đúng bảy ô. Thả sai vị trí không tiêu bước. Đi qua Xuất phát nhận lương một lần; không thu tiền ở các ô trung gian. Làm mới trang sau bước thứ ba vẫn còn bốn bước và không nhận lương lần nữa.
3. Sở hữu đủ một nhóm, nâng một ô lên cấp 1 và quan sát mô hình cao hơn, tiền thuê tăng trên thẻ. Khi đối thủ đáp xuống, tài khoản hai bên thay đổi đúng mức thuê mới. Không được nâng lệch cấp hoặc xây khi nhóm còn thế chấp.
4. Hai người cùng gửi một mức giá, chỉ một giá được chấp nhận. Trả giá mà mất mạng rồi gửi lại không thu hai lần. Nếu không có giá hợp lệ, đất vẫn vô chủ.
5. Kiểm tra riêng: ba lần tung đôi, lần thử ra tù thứ ba, thế chấp và chuộc, giao dịch có lãi chuyển nhượng, ngân hàng hết nhà, phá sản với chủ nợ và phá sản với ngân hàng.
6. Trên màn hình điện thoại, có thể chơi cả lượt và đọc thẻ chủ quyền không cần kéo tràn trang. Trên máy tính, các thao tác đi quân, đấu giá và mở thẻ đều dùng được bằng bàn phím.
7. Ngắt mạng giữa đấu giá hoặc khi đang nợ rồi vào lại đúng ghế. Nếu hết thời gian giữ ghế ở một quyết định bắt buộc, máy tiếp quản và ván tiếp tục với cùng trạng thái.

## 7. Cần chốt trước khi sản xuất

- Duyệt danh sách 40 ô, địa danh và phong cách minh họa. Các địa danh ở trên là ví dụ, chưa phải danh sách chính thức.
- Chốt bảng cân bằng kinh tế: tiền khởi đầu, lương qua Xuất phát, giá mua, phí xây, từng cấp thuê, từng thẻ và ngưỡng đấu giá. Đề xuất giữ tỷ lệ của bộ luật cổ điển ở bản đầu và đổi mệnh giá sang đồng trong game.
- Duyệt mốc giữ ghế 3 phút và phương án máy tiếp quản; đây là quyết định sản phẩm đề xuất. Sau vài ván mẫu với nhóm 2, 4 và 6 người, dùng dữ liệu thời lượng ván và số lần phải trợ giúp để điều chỉnh.
