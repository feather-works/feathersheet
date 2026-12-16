' Find com curinga e MatchCase: "ab*" com MatchCase não acha "ABC", só "abd"; sem MatchCase acha o primeiro.
'@dados A1 = ABC
'@dados A2 = abd
'@espera C1 = A2
'@espera C2 = A1
'@espera C3 = TRUE
Sub Teste()
    Range("C1").Value = Range("A1:A2").Find("ab*", After:=Range("A2"), LookAt:=xlWhole, MatchCase:=True).Address(False, False)
    Range("C2").Value = Range("A1:A2").Find("ab*", After:=Range("A2"), LookAt:=xlWhole, MatchCase:=False).Address(False, False)
    Range("C3").Value = Range("A1:A2").Find("x?C", LookAt:=xlWhole, MatchCase:=True) Is Nothing
End Sub
