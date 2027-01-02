// The line, the speeds and the points of RammingChart.cpp with small stand-ins for wx. Build:
//   awk '/^void Chart::recalculate_line\(\)/{p=1} /^BEGIN_EVENT_TABLE/{p=0} p' RammingChart.cpp > ramming-chart.inc
//   c++ -std=c++20 -I. ramming-chart.cpp -o ramming-chart
// Input rows: width spacing seconds count x y x y ...; output rows: stored text # volume # line.
#include <algorithm>
#include <cmath>
#include <iostream>
#include <sstream>
#include <string>
#include <utility>
#include <vector>
struct wxPoint { int x, y; wxPoint(int x = 0, int y = 0) : x(x), y(y) {}
  wxPoint& operator+=(const wxPoint& o) { x += o.x; y += o.y; return *this; } };
struct wxPoint2DDouble { double m_x, m_y; wxPoint2DDouble(double x = 0, double y = 0) : m_x(x), m_y(y) {}
  wxPoint2DDouble(const wxPoint& p) : m_x(p.x), m_y(p.y) {}
  wxPoint2DDouble& operator-=(const wxPoint2DDouble& o) { m_x -= o.m_x; m_y -= o.m_y; return *this; }
  wxPoint2DDouble operator+(const wxPoint2DDouble& o) const { return {m_x + o.m_x, m_y + o.m_y}; } };
struct wxRect { int x, y, w, h;
  int GetLeft() const { return x; } int GetTop() const { return y; } int GetRight() const { return x + w - 1; }
  int GetBottom() const { return y + h - 1; } int GetWidth() const { return w; } int GetHeight() const { return h; }
  wxPoint GetLeftBottom() const { return {GetLeft(), GetBottom()}; } };
struct wxRect2DDouble { double m_x = 0, m_y = 0, m_width = 0, m_height = 60; wxPoint2DDouble GetLeftTop() const { return {m_x, m_y}; } };
struct wxCommandEvent { wxCommandEvent(int) {} };
static const int EVT_WIPE_TOWER_CHART_CHANGED = 0;
static void wxPostEvent(void*, const wxCommandEvent&) {}
struct Chart {
  static const bool fixed_x = true; static const bool splines = true;
  struct ButtonToDrag { wxPoint2DDouble m_pos; wxPoint2DDouble get_pos() const { return m_pos; } };
  wxPoint math_to_screen(const wxPoint2DDouble& math) const {
        wxPoint screen;
        screen.x = (math.m_x-visible_area.m_x) * (m_rect.GetWidth()  / visible_area.m_width  );
        screen.y = (math.m_y-visible_area.m_y) * (m_rect.GetHeight() / visible_area.m_height );
        screen.y *= -1;
        screen += m_rect.GetLeftBottom();
        return screen;
  }
  wxPoint2DDouble screen_to_math(const wxPoint& screen) const {
        wxPoint2DDouble math = screen;
        math -= m_rect.GetLeftBottom();
        math.m_y *= -1;
        math.m_x *= visible_area.m_width   / m_rect.GetWidth();
        math.m_y *= visible_area.m_height / m_rect.GetHeight();
        return (math+visible_area.GetLeftTop());
  }
  void* GetParent() { return nullptr; } void Refresh() {}
  void recalculate_line(); std::vector<float> get_ramming_speed(float) const; std::vector<std::pair<float, float>> get_buttons() const;
  wxRect m_rect{50, 0, 430, 310}; std::vector<ButtonToDrag> m_buttons; std::vector<int> m_line_to_draw; wxRect2DDouble visible_area; float m_total_volume = 0.f;
};
#include "ramming-chart.inc"
int main() {
  std::string row;
  while (std::getline(std::cin, row)) {            // width spacing time n x y x y ...
    std::istringstream in(row); float width, spacing; double time; int n; in >> width >> spacing >> time >> n;
    Chart c; c.visible_area.m_width = time;
    for (int i = 0; i < n; ++i) { double x, y; in >> x >> y; c.m_buttons.push_back({{x, y}}); }
    c.recalculate_line();
    std::ostringstream out; out << width << " " << spacing;
    if (!c.m_line_to_draw.empty()) for (float s : c.get_ramming_speed(0.25f)) out << " " << s;
    out << "|"; for (auto& b : c.get_buttons()) out << " " << b.first << " " << b.second;
    std::cout << out.str() << " # " << c.m_total_volume << " #";
    for (int v : c.m_line_to_draw) std::cout << " " << v;
    std::cout << "\n";
  }
}
