#pragma once
#include "libslic3r/Config.hpp"
namespace Slic3r { namespace GUI { struct PlaterFailures { void update_slice_result_valid_state(bool) {} };
struct PartPlateListStub { void on_extruder_count_changed(int) {} std::vector<PlaterFailures> plates; std::vector<PlaterFailures>& get_plate_list() { return plates; } };
struct PlaterSidebar {
  void auto_calc_flushing_volumes(int, int=-1) {}
  void add_custom_filament(int) {}
  void delete_filament(int) {}
  void enable_purge_mode_btn(bool) {}
  void enable_nozzle_count_edit(bool) {}
  void reset_fila_switch() {}
};
struct Plater {
  const DynamicPrintConfig* cfg=nullptr;
  PlaterSidebar sidebar_obj;
  PartPlateListStub plate_list;
  const DynamicPrintConfig* config() const { return cfg; }
  PlaterSidebar& sidebar() { return sidebar_obj; }
  PartPlateListStub& get_partplate_list() { return plate_list; }
  void update(){}
  static int get_next_color_for_filament() { return 0; }
}; }}
