; A fragment stage that calls a [[visible]] function it only declares, the way CoreImage's
; generated stages (iconservicesagent, iOS 27 24B156) call custom_fn.MTL_VISIBLE_FN_REF.
; The definition comes from the pipeline's linked functions (linked_callee.ll):
;
;     [[visible]] float4 custom_fn(float4 p);
;     fragment float4 linkedCaller(float4 pos [[position]]) { return custom_fn(pos); }
;
; Drawn with RWA_TEST_LINK=linked_callee.bc:custom_fn, pixel (0, 0) is 1 1 0.25 1.
; Hand-written; nothing here comes out of Apple's libraries.

source_filename = "linkedCaller"
target datalayout = "e-p:64:64:64-i1:8:8-i8:8:8-i16:16:16-i32:32:32-i64:64:64-f32:32:32-f64:64:64-v16:16:16-v24:32:32-v32:32:32-v48:64:64-v64:64:64-v96:128:128-v128:128:128-v192:256:256-v256:256:256-v512:512:512-v1024:1024:1024-n8:16:32"
target triple = "air64_v27-apple-ios27.0.0"

declare <4 x float> @custom_fn.MTL_VISIBLE_FN_REF(<4 x float>) local_unnamed_addr

define <{ <4 x float> }> @linkedCaller(<4 x float> %0) local_unnamed_addr {
  %2 = tail call <4 x float> @custom_fn.MTL_VISIBLE_FN_REF(<4 x float> %0)
  %3 = insertvalue <{ <4 x float> }> undef, <4 x float> %2, 0
  ret <{ <4 x float> }> %3
}

!air.version = !{!0}
!air.language_version = !{!1}
!air.fragment = !{!2}

!0 = !{i32 2, i32 7, i32 0}
!1 = !{!"Metal", i32 3, i32 2, i32 0}
!2 = !{ptr @linkedCaller, !3, !5}
!3 = !{!4}
!4 = !{!"air.render_target", i32 0, i32 0, !"air.arg_type_name", !"float4", !"air.arg_name", !"out"}
!5 = !{!6}
!6 = !{i32 0, !"air.position", !"air.center", !"air.no_perspective", !"air.arg_type_name", !"float4", !"air.arg_name", !"pos"}
